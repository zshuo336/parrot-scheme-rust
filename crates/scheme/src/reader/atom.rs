use super::{
    Datum, Error, ErrorKind, HexScalar, Number, Reader, Result, delimiter, push_char, reserve_text,
    subsequent, symbol_literal,
};
use alloc::string::String;
use core::task::Poll;

#[derive(Default)]
enum AtomPhase {
    #[default]
    Plain,
    Prefix,
    Hex(HexScalar),
    Diagnostic(usize),
}

#[derive(Default)]
pub(super) struct Atom {
    units: usize,
    numeric_prefix: bool,
    phase: AtomPhase,
    decoded: String,
    invalid_subsequent: bool,
}

impl Atom {
    pub(super) fn read(&mut self, reader: &mut Reader<'_>, start: usize) -> Result<Poll<Datum>> {
        for _ in 0..256 {
            match &mut self.phase {
                AtomPhase::Diagnostic(offset) => {
                    return copy_diagnostic(reader, start, &mut self.decoded, offset);
                }
                AtomPhase::Plain => {
                    let first = self.units == 0;
                    let Some(c) = reader.peek()?.filter(|c| {
                        first
                            || !delimiter(*c)
                            || (*c == '#' && self.numeric_prefix && self.units % 2 == 0)
                    }) else {
                        return self.finish(reader, start);
                    };
                    reader.take()?;
                    self.units += c.len_utf16();
                    self.numeric_prefix = if first {
                        c == '#'
                    } else {
                        self.numeric_prefix
                            && if self.units % 2 == 0 {
                                matches!(c.to_ascii_lowercase(), 'e' | 'i' | 'b' | 'o' | 'd' | 'x')
                            } else {
                                c == '#'
                            }
                    };
                    if c == '\\' {
                        self.phase = AtomPhase::Prefix;
                    } else {
                        if self.units > 65536 {
                            return Err(token_limit());
                        }
                        self.invalid_subsequent |= !first && !subsequent(c);
                        push_char(&mut self.decoded, c)?;
                    }
                }
                AtomPhase::Prefix => {
                    match reader.peek()? {
                        Some('x') => {
                            reader.take()?;
                        }
                        Some(_) => {
                            return Err(reader.error("Expected inline identifier hex escape"));
                        }
                        None => {
                            return Err(reader.incomplete("Expected inline identifier hex escape"));
                        }
                    }
                    self.units += 1;
                    self.phase = AtomPhase::Hex(HexScalar::default());
                }
                AtomPhase::Hex(scalar) => {
                    let c = reader
                        .take()?
                        .ok_or_else(|| reader.incomplete("Unclosed inline hex escape"))?;
                    self.units += c.len_utf16();
                    if self.units > 65536 {
                        return Err(token_limit().at(reader.at));
                    }
                    if c == ';' {
                        let decoded = scalar
                            .finish()
                            .ok_or_else(|| reader.error("Invalid Unicode scalar"))?;
                        push_char(&mut self.decoded, decoded)?;
                        self.phase = AtomPhase::Plain;
                    } else if !scalar.push(c) {
                        return Err(reader.error("Invalid Unicode escape"));
                    }
                }
            }
        }
        if let Some(cancel) = reader.cancellation {
            cancel.check()?;
        }
        Ok(Poll::Pending)
    }

    fn finish(&mut self, reader: &Reader<'_>, start: usize) -> Result<Poll<Datum>> {
        let raw = &reader.source[start..reader.at];
        if raw.eq_ignore_ascii_case("#t") {
            return Ok(Poll::Ready(Datum::Boolean(true)));
        }
        if raw.eq_ignore_ascii_case("#f") {
            return Ok(Poll::Ready(Datum::Boolean(false)));
        }
        if let Some(n) = Number::parse_radix_with_resources(
            raw,
            reader.limits.number_bits,
            10,
            reader.budget,
            reader.cancellation,
        )? {
            return Ok(Poll::Ready(Datum::Number(n)));
        }
        // 特殊标识符的第一个字符需要看完整名称。数字与词法错误保留原优先级。
        let first = raw.chars().next().unwrap();
        if self.invalid_subsequent || (first != '\\' && !symbol_literal(raw, 0, first)) {
            const PREFIX: &str = "Invalid R6RS identifier: ";
            self.decoded.clear();
            reserve_text(&mut self.decoded, PREFIX.len() + raw.len())?;
            self.decoded.push_str(PREFIX);
            let mut offset = 0;
            let progress = copy_diagnostic(reader, start, &mut self.decoded, &mut offset)?;
            self.phase = AtomPhase::Diagnostic(offset);
            return Ok(progress);
        }
        Ok(Poll::Ready(Datum::Symbol(core::mem::take(
            &mut self.decoded,
        ))))
    }
}

fn copy_diagnostic(
    reader: &Reader<'_>,
    start: usize,
    text: &mut String,
    offset: &mut usize,
) -> Result<Poll<Datum>> {
    let raw = &reader.source[start..reader.at];
    let mut end = (*offset + 256).min(raw.len());
    while !raw.is_char_boundary(end) {
        end -= 1;
    }
    text.push_str(&raw[*offset..end]);
    if end == raw.len() {
        return Err(Error::from_message(ErrorKind::Reader, core::mem::take(text)).at(reader.at));
    }
    *offset = end;
    if let Some(cancel) = reader.cancellation {
        cancel.check()?;
    }
    Ok(Poll::Pending)
}

fn token_limit() -> Error {
    Error::try_message(ErrorKind::Restriction, "Token exceeds length limit")
}

pub(super) struct Character {
    first: char,
    units: usize,
    hex: bool,
    value: Option<u32>,
}

impl Character {
    pub(super) fn new(first: char) -> Self {
        Self {
            first,
            units: first.len_utf16(),
            hex: first == 'x',
            value: Some(0),
        }
    }

    pub(super) fn read(&mut self, reader: &mut Reader<'_>, start: usize) -> Result<Poll<Datum>> {
        for _ in 0..256 {
            let Some(c) = reader.peek()?.filter(|c| !delimiter(*c)) else {
                let raw = &reader.source[start + 2..reader.at];
                let value = if self.units == self.first.len_utf16() {
                    self.first
                } else {
                    match raw {
                        "nul" => '\0',
                        "alarm" => '\u{7}',
                        "backspace" => '\u{8}',
                        "tab" => '\t',
                        "linefeed" | "newline" => '\n',
                        "vtab" => '\u{b}',
                        "page" => '\u{c}',
                        "return" => '\r',
                        "esc" => '\u{1b}',
                        "space" => ' ',
                        "delete" => '\u{7f}',
                        _ if self.hex => self
                            .value
                            .and_then(char::from_u32)
                            .ok_or_else(|| reader.error("Invalid character scalar"))?,
                        _ => return Err(reader.error("Unknown character name")),
                    }
                };
                return Ok(Poll::Ready(Datum::Character(value)));
            };
            if delimiter(self.first) {
                return Err(reader.error("Character must be delimited"));
            }
            reader.take()?;
            self.units += c.len_utf16();
            if self.units > 65536 {
                return Err(token_limit());
            }
            if self.hex {
                if let Some(digit) = c.to_digit(16) {
                    self.value = self
                        .value
                        .and_then(|v| v.checked_mul(16)?.checked_add(digit));
                } else {
                    self.hex = false;
                }
            }
        }
        if let Some(cancel) = reader.cancellation {
            cancel.check()?;
        }
        Ok(Poll::Pending)
    }
}
