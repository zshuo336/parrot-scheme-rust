use parrot_scheme_rust::{
    Cancellation, DatumInput, Error, ErrorKind, Limits, SourceText, StreamDatumReader,
};
use std::cell::Cell;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Callback {
    Peek,
    Take,
}
#[derive(Clone, Copy)]
enum Fault {
    Error,
    Changed,
    Gone,
}

struct Input<'a> {
    remaining: &'a str,
    at: Rc<Cell<usize>>,
    seen: Rc<Cell<usize>>,
    calls: Rc<Cell<usize>>,
    operation: Callback,
    fail_at: Option<usize>,
    fault: Fault,
}

impl Input<'_> {
    fn trigger(&self, operation: Callback) -> bool {
        if self.operation != operation {
            return false;
        }
        let n = self.calls.get();
        self.calls.set(n + 1);
        self.fail_at == Some(n)
    }
}

impl DatumInput for Input<'_> {
    fn peek(&mut self, ahead: usize) -> parrot_scheme_rust::Result<Option<char>> {
        assert!(ahead < 6);
        if self.trigger(Callback::Peek) {
            return Err(Error::new(ErrorKind::Io, "peek fault"));
        }
        let next = self.remaining.char_indices().nth(ahead);
        if let Some((offset, c)) = next {
            self.seen
                .set(self.seen.get().max(self.at.get() + offset + c.len_utf8()));
        }
        Ok(next.map(|(_, c)| c))
    }
    fn take(&mut self) -> parrot_scheme_rust::Result<Option<char>> {
        if self.trigger(Callback::Take) {
            return match self.fault {
                Fault::Error => Err(Error::new(ErrorKind::Io, "take fault")),
                Fault::Changed => Ok(Some('\u{0}')),
                Fault::Gone => Ok(None),
            };
        }
        let next = self.remaining.chars().next();
        if let Some(c) = next {
            self.remaining = &self.remaining[c.len_utf8()..];
            self.at.set(self.at.get() + c.len_utf8());
        }
        Ok(next)
    }
}

fn read(
    source: &str,
    operation: Callback,
    fail_at: Option<usize>,
    fault: Fault,
) -> (usize, usize, usize, Option<Error>) {
    let at = Rc::new(Cell::new(0));
    let calls = Rc::new(Cell::new(0));
    let seen = Rc::new(Cell::new(0));
    let input = Input {
        remaining: source,
        at: at.clone(),
        calls: calls.clone(),
        seen: seen.clone(),
        operation,
        fail_at,
        fault,
    };
    let mut reader = StreamDatumReader::new(
        "callback.ss",
        input,
        Limits::default(),
        Cancellation::default(),
    )
    .unwrap();
    loop {
        match reader.read_next() {
            Ok(Some(_)) => {}
            Ok(None) => return (at.get(), calls.get(), seen.get(), None),
            Err(error) => return (at.get(), calls.get(), seen.get(), Some(error)),
        }
    }
}

fn main() {
    let source = "1\r\n;中😀\r\u{85}#|注|#\u{2028}(a . b) #vu8(0 255) \"水\" #;ignored #t";
    let text = SourceText::new("callback.ss", source);
    let mut checked = 0;
    for operation in [Callback::Peek, Callback::Take] {
        let (end, calls, _, error) = read(source, operation, None, Fault::Error);
        assert!(error.is_none());
        assert_eq!(end, source.len());
        for n in 0..calls {
            let faults: &[Fault] = match operation {
                Callback::Peek => &[Fault::Error],
                Callback::Take => &[Fault::Error, Fault::Changed, Fault::Gone],
            };
            for &fault in faults {
                let (cursor, observed, seen, err) = read(source, operation, Some(n), fault);
                let e = err.expect("injected fault must leave the public reader");
                assert_eq!(observed, n + 1);
                match fault {
                    Fault::Error => {
                        assert_eq!(e.kind, ErrorKind::Io);
                        assert_eq!(
                            e.message,
                            if operation == Callback::Peek {
                                "peek fault"
                            } else {
                                "take fault"
                            }
                        );
                    }
                    _ => assert_eq!(e.kind, ErrorKind::Reader),
                }
                let span = e.span.unwrap();
                let expected = text.span(cursor, cursor);
                assert_eq!(
                    (span.start_byte, span.end_byte, e.offset),
                    (cursor, cursor, Some(cursor))
                );
                // 输入提供了当前字符时，文本和流式定位应一致。CR 后若 peek
                // 回调自己失败，宿主尚未提供配对字符，单独记录这个未知边界。
                let unknown_next = seen == cursor
                    && source[..cursor].ends_with('\r')
                    && source[cursor..].starts_with(['\n', '\u{85}']);
                let position = if unknown_next {
                    (expected.line + 1, 1)
                } else {
                    (expected.line, expected.column)
                };
                assert_eq!((span.line, span.column), position);
                checked += 1;
            }
        }
        println!("{operation:?} {calls}");
    }
    println!("PASS {checked}");
}
