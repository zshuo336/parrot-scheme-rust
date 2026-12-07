use super::{
    Datum, Error, ErrorKind, HexScalar, Number, Reader, Result, delimiter, push_char, reserve_text,
    subsequent, symbol_literal,
};
use super::{exact_decimal::ExactDecimal, exact_rectangular::ExactRectangular};
use crate::integer_input::IntegerDigits;
use crate::number::{LiteralReduction, Reduction};
use alloc::boxed::Box;
use alloc::string::String;
use core::task::Poll;

#[derive(Default)]
enum AtomPhase {
    #[default]
    Plain,
    Prefix,
    Hex(HexScalar),
    Diagnostic(usize),
    Number(NumberInput),
    ExactDecimal(ExactDecimal),
    ExactRectangular(Box<ExactRectangular>),
}

#[derive(Default)]
pub(super) struct Atom {
    units: usize,
    numeric_prefix: bool,
    phase: AtomPhase,
    decoded: String,
    invalid_subsequent: bool,
    maximum_digit: u32,
    separator: Option<(usize, char)>,
    imaginary_suffix: bool,
}

impl Atom {
    pub(super) fn read(&mut self, reader: &mut Reader<'_>, start: usize) -> Result<Poll<Datum>> {
        for _ in 0..256 {
            match &mut self.phase {
                AtomPhase::Diagnostic(offset) => {
                    return copy_diagnostic(reader, start, &mut self.decoded, offset);
                }
                AtomPhase::ExactDecimal(decimal) => {
                    let raw = &reader.source[start..reader.at];
                    return match decimal.read(raw, reader)? {
                        Poll::Ready(Some(number)) => Ok(Poll::Ready(Datum::Number(number))),
                        Poll::Ready(None) => self.finish_general(reader, start),
                        Poll::Pending => Ok(Poll::Pending),
                    };
                }
                AtomPhase::ExactRectangular(rectangular) => {
                    let raw = &reader.source[start..reader.at];
                    return match rectangular.read(raw, reader)? {
                        Poll::Ready(Some(number)) => Ok(Poll::Ready(Datum::Number(number))),
                        Poll::Ready(None) => self.finish_general(reader, start),
                        Poll::Pending => Ok(Poll::Pending),
                    };
                }
                AtomPhase::Number(number) => {
                    return number.read(reader, &reader.source[start..reader.at]);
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
                    let body_start = first || self.numeric_prefix;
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
                    if self.imaginary_suffix {
                        self.maximum_digit = 16;
                    } else if !(self.numeric_prefix || body_start && matches!(c, '+' | '-'))
                        && self.maximum_digit < 16
                    {
                        match c {
                            '/' | '+' | '-' if self.separator.is_none() => {
                                self.separator = Some((reader.at - start - 1, c));
                            }
                            'i' | 'I' => self.imaginary_suffix = true,
                            _ => {
                                self.maximum_digit =
                                    self.maximum_digit.max(c.to_digit(16).unwrap_or(16))
                            }
                        }
                    }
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
        if raw.len() > 256 && self.maximum_digit < 16 {
            if let Some(number) = NumberInput::new(raw, self, reader)? {
                self.phase = AtomPhase::Number(number);
                return Ok(Poll::Pending);
            }
        }
        if raw.starts_with('#') {
            if let Some(rectangular) = ExactRectangular::new(raw)? {
                self.phase = AtomPhase::ExactRectangular(rectangular);
                return Ok(Poll::Pending);
            }
            if let Some(decimal) = ExactDecimal::new(raw) {
                self.phase = AtomPhase::ExactDecimal(decimal);
                return Ok(Poll::Pending);
            }
        }
        self.finish_general(reader, start)
    }

    fn finish_general(&mut self, reader: &Reader<'_>, start: usize) -> Result<Poll<Datum>> {
        let raw = &reader.source[start..reader.at];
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

enum ComponentStage {
    Real,
    PureImaginary,
    Numerator,
    Denominator(num_bigint::BigInt),
    Reduction(Box<LiteralReduction>),
    RealPart,
    ImaginaryPart(Number),
}

struct NumberInput {
    start: usize,
    end: usize,
    radix: u32,
    negative: bool,
    exact: Option<bool>,
    digits: IntegerDigits,
    stage: ComponentStage,
}

impl NumberInput {
    fn new(raw: &str, atom: &Atom, reader: &Reader<'_>) -> Result<Option<Self>> {
        use crate::number::NumericPrefix;
        let Some(prefix) = NumericPrefix::parse(raw, 10) else {
            return Ok(None);
        };
        let body = prefix.body.strip_prefix(['+', '-']).unwrap_or(prefix.body);
        let start = raw.len() - body.len();
        let body_end = raw.len() - usize::from(atom.imaginary_suffix);
        let (end, stage) = match (atom.separator, atom.imaginary_suffix) {
            (None, false) => (body_end, ComponentStage::Real),
            (None, true) if body.len() != prefix.body.len() => {
                (body_end, ComponentStage::PureImaginary)
            }
            (Some((index, '/')), false) if index + 1 < body_end => {
                (index, ComponentStage::Numerator)
            }
            (Some((index, '+' | '-')), true) if index + 1 < body_end => {
                (index, ComponentStage::RealPart)
            }
            _ => return Ok(None),
        };
        // Complex exponents, invalid digits and prefix errors retain the full parser's ordering.
        if start >= end
            || atom.maximum_digit >= prefix.radix
            || !char::from(raw.as_bytes()[start]).is_digit(prefix.radix)
        {
            return Ok(None);
        }
        Number::charge_parse(raw, reader.budget, reader.cancellation)?;
        let digits = Self::digits(end - start, prefix.radix, reader)?;
        Ok(Some(Self {
            start,
            end,
            negative: prefix.body.starts_with('-'),
            radix: prefix.radix,
            exact: prefix.exact,
            digits,
            stage,
        }))
    }

    fn digits(len: usize, radix: u32, reader: &Reader<'_>) -> Result<IntegerDigits> {
        let width = u32::BITS - (radix - 1).leading_zeros();
        crate::runtime_costs::integer_bits(
            len as u64 * u64::from(width),
            reader.budget,
            reader.cancellation,
        )?;
        Ok(IntegerDigits::new(len, radix))
    }

    fn read(&mut self, reader: &Reader<'_>, raw: &str) -> Result<Poll<Datum>> {
        use num_bigint::{BigInt, Sign};
        use num_rational::BigRational;
        if let Some(token) = reader.cancellation {
            token.check()?;
        }
        if let ComponentStage::Reduction(state) = &mut self.stage {
            return Ok(match state.advance()? {
                Poll::Pending => Poll::Pending,
                Poll::Ready(r) => Poll::Ready(Datum::Number(Number::finish_real(
                    r,
                    reader.limits.number_bits,
                    self.exact,
                    self.negative,
                )?)),
            });
        }
        let Poll::Ready(magnitude) = self.digits.read(&raw.as_bytes()[self.start..self.end])?
        else {
            return Ok(Poll::Pending);
        };
        let negative_component =
            self.negative && !matches!(self.stage, ComponentStage::Denominator(_));
        let sign = if negative_component {
            Sign::Minus
        } else {
            Sign::Plus
        };
        let integer = BigInt::from_biguint(sign, magnitude);
        let finish =
            |r, negative| Number::finish_real(r, reader.limits.number_bits, self.exact, negative);
        let stage = core::mem::replace(&mut self.stage, ComponentStage::Real);
        let number = match stage {
            ComponentStage::Numerator | ComponentStage::RealPart => {
                let separator = self.end;
                self.start = separator + 1;
                if matches!(stage, ComponentStage::Numerator) {
                    self.stage = ComponentStage::Denominator(integer);
                    self.end = raw.len();
                    // Keep the lexical numerator sign for an inexact negative zero.
                } else {
                    self.stage = ComponentStage::ImaginaryPart(finish(
                        BigRational::from_integer(integer),
                        self.negative,
                    )?);
                    self.negative = raw.as_bytes()[separator] == b'-';
                    self.end = raw.len() - 1;
                }
                self.digits = Self::digits(self.end - self.start, self.radix, reader)?;
                return Ok(Poll::Pending);
            }
            ComponentStage::Denominator(numerator) => {
                if integer.sign() == Sign::NoSign {
                    return Err(Error::try_message(
                        ErrorKind::Reader,
                        "Invalid number syntax",
                    ));
                }
                match Reduction::new(numerator, integer)? {
                    Reduction::Ready(r) => finish(r, self.negative)?,
                    Reduction::Pending(state) => {
                        self.stage = ComponentStage::Reduction(state);
                        return Ok(Poll::Pending);
                    }
                }
            }
            ComponentStage::Reduction(_) => unreachable!(),
            ComponentStage::PureImaginary => Number::rectangular(
                Number::integer(0),
                finish(BigRational::from_integer(integer), self.negative)?,
            )?,
            ComponentStage::ImaginaryPart(real) => Number::rectangular(
                real,
                finish(BigRational::from_integer(integer), self.negative)?,
            )?,
            ComponentStage::Real => finish(BigRational::from_integer(integer), self.negative)?,
        };
        Ok(Poll::Ready(Datum::Number(number)))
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
