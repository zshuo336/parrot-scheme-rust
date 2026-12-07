use parrot_scheme_rust::{Cancellation, ErrorKind, HostIo, HostIoResult, HostStream, Vm};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

#[derive(Default)]
pub struct Streams {
    input: Mutex<VecDeque<u8>>,
    output: Mutex<Vec<u8>>,
    error: Mutex<Vec<u8>>,
    fail_read: bool,
    fail_write: bool,
    fail_flush: bool,
    single_read: bool,
    reads: AtomicUsize,
    flushes: AtomicUsize,
    cancel: Option<Cancellation>,
}

#[test]
fn temporary_eof_on_host_input_is_consumed_by_read() {
    struct Segments(Mutex<VecDeque<Option<u8>>>);
    impl HostIo for Segments {
        fn read(&self, buffer: &mut [u8]) -> HostIoResult<usize> {
            match self.0.lock().unwrap().pop_front().flatten() {
                Some(byte) => {
                    buffer[0] = byte;
                    Ok(1)
                }
                None => Ok(0),
            }
        }
        fn write(&self, _: HostStream, _: &[u8]) -> HostIoResult<()> {
            Ok(())
        }
        fn flush(&self, _: HostStream) -> HostIoResult<()> {
            Ok(())
        }
    }
    let input = Segments(Mutex::new(
        [None, Some(b'('), Some(b')'), None, Some(b'Z')].into(),
    ));
    let mut vm = Vm::default();
    vm.set_host_io(Some(Arc::new(input))).unwrap();
    let value = vm.eval("(import (rnrs)) (let* ((peek (port-eof? (current-input-port))) (x (read))
        (y (read)) (z (read-char)) (v (read-char))) (list peek (eof-object? x) y (eof-object? z) (char->integer v)))").unwrap();
    assert_eq!(value.values, ["(#t #t () #t 90)"]);
}
impl Streams {
    fn input(text: &str) -> Self {
        Self {
            input: Mutex::new(text.bytes().collect()),
            ..Self::default()
        }
    }
    fn output(&self) -> String {
        String::from_utf8(self.output.lock().unwrap().clone()).unwrap()
    }
}
impl HostIo for Streams {
    fn read(&self, buffer: &mut [u8]) -> HostIoResult<usize> {
        let before = self.reads.fetch_add(1, Ordering::SeqCst);
        if self.fail_read || self.single_read && before > 0 {
            return Err(std::io::Error::other("offline").into());
        }
        let mut source = self.input.lock().unwrap();
        if let (Some(target), Some(value)) = (buffer.first_mut(), source.pop_front()) {
            *target = value;
            Ok(1)
        } else {
            Ok(0)
        }
    }
    fn write(&self, stream: HostStream, bytes: &[u8]) -> HostIoResult<()> {
        if self.fail_write {
            return Err(std::io::Error::other("offline").into());
        }
        if stream == HostStream::Output {
            self.output.lock().unwrap().extend_from_slice(bytes)
        } else {
            self.error.lock().unwrap().extend_from_slice(bytes)
        };
        if let Some(cancel) = &self.cancel {
            cancel.cancel()
        }
        Ok(())
    }
    fn flush(&self, _: HostStream) -> HostIoResult<()> {
        self.flushes.fetch_add(1, Ordering::SeqCst);
        if self.fail_flush {
            Err(std::io::Error::other("flush failed").into())
        } else {
            Ok(())
        }
    }
}
fn engine(streams: Arc<Streams>) -> Vm {
    let mut vm = Vm::default();
    vm.set_host_io(Some(streams)).unwrap();
    vm
}
#[test]
fn shared_streams_and_error_separation() {
    let streams = Arc::new(Streams::input("AB"));
    let mut vm = engine(streams.clone());
    let program = "(import (rnrs)) (define raw (standard-output-port)) (display \"中文\") (put-u8 raw 33) (display \"错\" (current-error-port)) (put-u8 (standard-error-port) 33) (list (read-char) (get-u8 (standard-input-port)) (binary-port? raw) (eq? (port-transcoder (current-output-port)) (native-transcoder)) (port-has-port-position? raw))";
    assert_eq!(vm.eval(program).unwrap().values, ["(#\\x41 66 #t #t #f)"]);
    assert_eq!(streams.output(), "中文!");
    assert_eq!(*streams.error.lock().unwrap(), "错!".as_bytes());
}

#[cfg(feature = "std")]
#[test]
fn binary_host_streams_and_macro_expansion_use_the_requested_working_directory() {
    use parrot_scheme_rust::{Engine, EngineConfig};
    let directory = super::java_files::directory_suffix_fixture("binary-macro-streams");
    let expected = [0, 255, 13, 10, 128];
    std::fs::write(directory.root.join("payload"), expected).unwrap();
    std::fs::write(directory.root.join("name"), r#""payload""#).unwrap();
    let streams = Arc::new(Streams::input("U"));
    let config = EngineConfig {
        host_io: Some(streams.clone()),
        ..EngineConfig::default()
    }
    .with_working_directory(&directory.root)
    .unwrap();
    let program = r#"(import (for (rnrs) run expand))
        (define-syntax filename (lambda (s) (syntax-case s () [(k)
          (datum->syntax #'k (call-with-input-file "name" read))])))
        (call-with-port (standard-output-port) (lambda (out)
          (put-bytevector out (call-with-port (open-file-input-port (filename)) get-bytevector-all))))
        (put-u8 (standard-error-port) (get-u8 (standard-input-port)))"#;
    Engine::new(config)
        .evaluate_named("binary-host.ss", program)
        .unwrap();
    assert_eq!(streams.output.lock().unwrap().as_slice(), expected);
    assert_eq!(streams.error.lock().unwrap().as_slice(), [85]);
}
#[test]
fn expansion_session_flushes_once_after_all_transformer_applications() {
    let streams = Arc::new(Streams::default());
    let mut vm = engine(streams.clone());
    assert_eq!(
        vm.eval(
            "(import (for (rnrs) run expand)) (define-syntax m (lambda (s) #'42)) (list (m) (m))"
        )
        .unwrap()
        .values,
        ["(42 42)"]
    );
    assert_eq!(streams.flushes.load(Ordering::SeqCst), 4);
}
#[test]
fn expansion_applications_preserve_pending_utf8_octets() {
    let mut vm = Vm::default();
    let result = vm.eval("(import (for (rnrs) run expand)) (define-syntax m (lambda (s) (syntax-case s () ((_ n) (begin (put-u8 (standard-output-port) (syntax->datum #'n)) #'0))))) (m 228) (m 184) (m 173) 42").unwrap();
    assert_eq!(result.values, ["42"]);
    assert_eq!(result.output, "\u{4e2d}");
}
#[test]
fn expansion_finalization_preserves_trailing_incomplete_utf8() {
    let source = "(import (for (rnrs) run expand)) (define-syntax m (lambda (s) (put-u8 (standard-output-port) 228) #'0)) (m) (display \"runtime;\") 42";
    let mut vm = Vm::default();
    let result = vm.eval(source).unwrap();
    assert_eq!(result.values, ["42"]);
    assert_eq!(result.output, "runtime;\u{fffd}");
    assert_eq!(vm.eval("42").unwrap().output, "");
    for (tail, kind, output) in [
        (
            "(display \"runtime;\") (car 1)",
            ErrorKind::Type,
            "runtime;\u{fffd}",
        ),
        ("(if)", ErrorKind::Compile, "\u{fffd}"),
    ] {
        let source = format!(
            "(import (for (rnrs) run expand)) (define-syntax m (lambda (s) (put-u8 (standard-output-port) 228) #'0)) (m) {tail}"
        );
        assert_eq!(vm.eval(&source).unwrap_err().kind, kind);
        assert_eq!(vm.captured_output(), output);
        assert_eq!(vm.eval("42").unwrap().output, "");
    }
}
#[test]
fn input_normalization_and_datums() {
    let mut vm = engine(Arc::new(Streams::input("😀\r\n(a 1)")));
    assert_eq!(vm.eval("(import (rnrs)) (list (get-line (current-input-port)) (read) (eof-object? (read-char)))").unwrap().values,["(\"😀\" (a 1) #t)"]);
}
#[test]
fn independent_lookahead() {
    let mut vm = engine(Arc::new(Streams::input("AB")));
    assert_eq!(vm.eval("(import (rnrs)) (define a (standard-input-port)) (define b (standard-input-port)) (list (lookahead-u8 a) (get-u8 b) (get-u8 a) (eof-object? (get-u8 a)))").unwrap().values,["(65 66 65 #t)"]);
}
#[test]
fn transfer_lookahead() {
    let mut vm = engine(Arc::new(Streams::input("AB")));
    assert_eq!(vm.eval("(import (rnrs)) (define raw (standard-input-port)) (define ignored (lookahead-u8 raw)) (define text (transcoded-port raw (native-transcoder))) (close-port raw) (list (get-char text) (get-char text) (guard (c ((assertion-violation? c) #t)) (get-u8 raw)))").unwrap().values,["(#\\x41 #\\x42 #t)"]);
}
#[test]
fn borrowed_streams_are_not_closed() {
    struct Borrowed {
        streams: Arc<Streams>,
        dropped: Arc<AtomicUsize>,
    }
    impl HostIo for Borrowed {
        fn read(&self, buffer: &mut [u8]) -> HostIoResult<usize> {
            self.streams.read(buffer)
        }
        fn write(&self, stream: HostStream, bytes: &[u8]) -> HostIoResult<()> {
            self.streams.write(stream, bytes)
        }
        fn flush(&self, stream: HostStream) -> HostIoResult<()> {
            self.streams.flush(stream)
        }
    }
    impl Drop for Borrowed {
        fn drop(&mut self) {
            self.dropped.fetch_add(1, Ordering::SeqCst);
        }
    }
    let streams = Arc::new(Streams::input("AB"));
    let dropped = Arc::new(AtomicUsize::new(0));
    let mut vm = Vm::default();
    vm.set_host_io(Some(Arc::new(Borrowed {
        streams: streams.clone(),
        dropped: dropped.clone(),
    })))
    .unwrap();
    vm.eval("(import (rnrs)) (close-port (current-input-port)) (close-port (current-output-port)) (close-port (standard-error-port))").unwrap();
    assert_eq!(dropped.load(Ordering::SeqCst), 0);
    assert_eq!(
        vm.eval("(import (rnrs)) (display \"ok\") (read-char)")
            .unwrap()
            .values,
        ["#\\x41"]
    );
    assert_eq!(streams.output(), "ok");
    assert_eq!(dropped.load(Ordering::SeqCst), 0);
    drop(vm);
    assert_eq!(dropped.load(Ordering::SeqCst), 1);
}
#[test]
fn binary_utf8_capture() {
    let mut vm = Vm::default();
    let first=vm.eval("(import (rnrs)) (define p (standard-output-port)) (put-bytevector p #vu8(240 159)) (put-bytevector p #vu8(152 128)) (display \"中文\") (put-u8 p 240)").unwrap();
    assert_eq!(first.output, "😀中文�");
    assert_eq!(
        first.output + &vm.eval("(display \"A\")").unwrap().output,
        "😀中文�A"
    );
}
#[test]
fn binary_utf8_capture_replaces_malformed_sequences_like_jdk() {
    for (bytes, expected) in [
        ("255", "\u{fffd}"),
        ("237 160 128", "\u{fffd}"),
        ("237 160", "\u{fffd}"),
        ("224 128 128", "\u{fffd}\u{fffd}\u{fffd}"),
        ("226 130 65", "\u{fffd}A"),
        ("240 159 152 128", "\u{1f600}"),
        ("244 144 128 128", "\u{fffd}\u{fffd}\u{fffd}\u{fffd}"),
        ("237 160 65", "\u{fffd}A"),
    ] {
        let result = Vm::default()
            .eval(&format!(
                "(import (rnrs)) (put-bytevector (standard-output-port) #vu8({bytes})) 42"
            ))
            .unwrap();
        assert_eq!(result.values, ["42"]);
        assert_eq!(result.output, expected, "{bytes}");
    }
}
#[test]
fn read_failure_condition_and_cause() {
    let mut vm = engine(Arc::new(Streams {
        fail_read: true,
        ..Default::default()
    }));
    assert_eq!(vm.eval("(import (rnrs)) (guard (c ((i/o-read-error? c) (eq? (i/o-error-port c) (current-input-port)))) (read-char))").unwrap().values,["#t"]);
    let failure = vm.eval("(read-char)").unwrap_err();
    assert_eq!(failure.kind, ErrorKind::Io);
    assert!(
        failure
            .cause
            .unwrap()
            .downcast_ref::<std::io::Error>()
            .is_some()
    );
}
#[test]
fn write_failure_ports() {
    let mut vm = engine(Arc::new(Streams {
        fail_write: true,
        ..Default::default()
    }));
    assert_eq!(vm.eval("(import (rnrs)) (define raw (standard-output-port)) (list (guard (c ((i/o-write-error? c) (eq? (i/o-error-port c) (current-output-port)))) (display \"x\")) (guard (c ((i/o-write-error? c) (eq? (i/o-error-port c) raw))) (put-u8 raw 1)))").unwrap().values,["(#t #t)"]);
    let failure = vm.eval("(display \"x\")").unwrap_err();
    assert_eq!(failure.kind, ErrorKind::Io);
    assert!(
        failure
            .cause
            .as_ref()
            .unwrap()
            .downcast_ref::<std::io::Error>()
            .is_some()
    );
    assert!(failure.condition.is_some());
}
#[test]
fn both_flush_failures_are_reported() {
    let streams = Arc::new(Streams {
        fail_flush: true,
        ..Default::default()
    });
    let mut vm = engine(streams.clone());
    let failure = vm.eval("42").unwrap_err();
    assert_eq!(failure.kind, ErrorKind::Io);
    assert_eq!(streams.flushes.load(Ordering::SeqCst), 2);
    assert_eq!(failure.suppressed.len(), 1);
}

#[derive(Default)]
struct FlushEvents {
    events: Mutex<Vec<String>>,
    failures: AtomicUsize,
}
impl HostIo for FlushEvents {
    fn read(&self, _: &mut [u8]) -> HostIoResult<usize> {
        Ok(0)
    }
    fn write(&self, stream: HostStream, bytes: &[u8]) -> HostIoResult<()> {
        self.events
            .lock()
            .unwrap()
            .push(format!("write:{stream:?}:{bytes:?}"));
        Ok(())
    }
    fn flush(&self, stream: HostStream) -> HostIoResult<()> {
        self.events
            .lock()
            .unwrap()
            .push(format!("flush:{stream:?}"));
        if self
            .failures
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
            .is_ok()
        {
            Err(std::io::Error::other("flush failed").into())
        } else {
            Ok(())
        }
    }
}
fn flush_vm(host: Arc<FlushEvents>) -> Vm {
    let mut vm = Vm::default();
    vm.set_host_io(Some(host)).unwrap();
    vm
}
#[test]
fn borrowed_output_flushes_after_every_octet_in_program_order() {
    let host = Arc::new(FlushEvents::default());
    let result = flush_vm(host.clone())
        .eval("(import (rnrs)) (display \"中\") (put-u8 (standard-error-port) 66) 42")
        .unwrap();
    assert_eq!(result.values, ["42"]);
    assert_eq!(
        *host.events.lock().unwrap(),
        [
            "write:Output:[228]",
            "flush:Output",
            "write:Output:[184]",
            "flush:Output",
            "write:Output:[173]",
            "flush:Output",
            "write:Error:[66]",
            "flush:Error",
            "flush:Output",
            "flush:Error"
        ]
    );
}
#[test]
fn a_write_flush_failure_is_catchable_at_the_requested_port_before_later_bytes() {
    let host = Arc::new(FlushEvents {
        failures: AtomicUsize::new(1),
        ..Default::default()
    });
    let result = flush_vm(host.clone()).eval("(import (rnrs)) (define p (current-output-port)) (guard (c ((i/o-write-error? c) (eq? (i/o-error-port c) p))) (display \"ab\" p))").unwrap();
    assert_eq!(result.values, ["#t"]);
    assert_eq!(
        *host.events.lock().unwrap(),
        [
            "write:Output:[97]",
            "flush:Output",
            "flush:Output",
            "flush:Error"
        ]
    );
}
#[test]
fn borrowed_output_close_flushes_once_and_remains_closed_after_failure() {
    let host = Arc::new(FlushEvents {
        failures: AtomicUsize::new(1),
        ..Default::default()
    });
    let result = flush_vm(host.clone()).eval("(import (rnrs)) (define p (standard-output-port)) (define failed (guard (c ((i/o-write-error? c) (eq? (i/o-error-port c) p))) (close-port p))) (close-port p) (list failed (guard (c ((assertion-violation? c) #t)) (put-u8 p 65)))").unwrap();
    assert_eq!(result.values, ["(#t #t)"]);
    assert_eq!(
        *host.events.lock().unwrap(),
        ["flush:Output", "flush:Output", "flush:Error"]
    );
}
#[test]
fn read_some_does_not_wait_for_more() {
    let streams = Arc::new(Streams {
        single_read: true,
        ..Streams::input("A")
    });
    let mut vm = engine(streams.clone());
    assert_eq!(
        vm.eval("(import (rnrs)) (get-bytevector-some (standard-input-port))")
            .unwrap()
            .values,
        ["#vu8(65)"]
    );
    assert_eq!(streams.reads.load(Ordering::SeqCst), 1);
}
#[test]
fn datum_read_returns_before_stream_eof() {
    struct NoEof(Mutex<VecDeque<u8>>);
    impl HostIo for NoEof {
        fn read(&self, buffer: &mut [u8]) -> HostIoResult<usize> {
            let byte = self
                .0
                .lock()
                .unwrap()
                .pop_front()
                .ok_or_else(|| std::io::Error::other("reader waited past completed datum"))?;
            buffer[0] = byte;
            Ok(1)
        }
        fn write(&self, _: HostStream, _: &[u8]) -> HostIoResult<()> {
            Ok(())
        }
        fn flush(&self, _: HostStream) -> HostIoResult<()> {
            Ok(())
        }
    }
    for input in ["(a 42)", "42 ", "\"hello\"", "#(1 2)", "#;ignored '(a . b)"] {
        let mut vm = Vm::default();
        vm.set_host_io(Some(Arc::new(NoEof(Mutex::new(input.bytes().collect())))))
            .unwrap();
        let expected = Vm::default()
            .eval(&format!("'{}", input.trim_start_matches("#;ignored ")))
            .unwrap()
            .values;
        let actual = vm.eval("(read)").unwrap().values;
        // The quoted datum is itself the expected data when the input starts with quote.
        assert_eq!(actual, expected, "{input:?}");
    }
}
#[test]
fn long_host_stream_keeps_only_unconsumed_input() {
    let mut vm = Vm::new(parrot_scheme_rust::Limits {
        heap_bytes: 256 * 1024,
        instructions: 10_000_000,
        ..Default::default()
    })
    .unwrap();
    vm.set_host_io(Some(Arc::new(Streams::input(&"a".repeat(100_000)))))
        .unwrap();
    assert_eq!(
        vm.eval("(let loop ((n 0)) (if (eof-object? (read-char)) n (loop (+ n 1))))")
            .unwrap()
            .values,
        ["100000"]
    );
}
#[test]
fn compilation_cancels_on_first_output() {
    for transformer in [
        "(begin (display \"initializing\") (let loop () (loop)))",
        "(lambda (s) (display \"applying\") (let loop () (loop)))",
    ] {
        let token = Cancellation::default();
        let streams = Arc::new(Streams {
            cancel: Some(token.clone()),
            ..Default::default()
        });
        let mut vm = engine(streams.clone());
        vm.set_cancellation(token).unwrap();
        let source =
            format!("(import (for (rnrs) run expand)) (define-syntax m {transformer}) (m)");
        assert_eq!(vm.eval(&source).unwrap_err().kind, ErrorKind::Cancelled);
        assert_eq!(streams.output().chars().count(), 1);
        vm.set_cancellation(Cancellation::default()).unwrap();
        assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    }
}
