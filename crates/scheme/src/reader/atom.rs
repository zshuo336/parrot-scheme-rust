use super::{
    Datum, Error, ErrorKind, HexScalar, Number, Reader, Result, delimiter, push_char, reserve_text,
    subsequent, symbol_literal,
};
use super::{exact_decimal::ExactDecimal, exact_rectangular::ExactRectangular};
use crate::integer_input::IntegerDigits;
use crate::number::{LiteralReduction, Reduction};
use alloc::boxed::Box;
use alloc::string::String;
use core::{num::NonZeroUsize, task::Poll};

enum AtomPhase {
    Plain(NumericMarks),
    Prefix,
    Hex(HexScalar),
    Diagnostic(usize),
    Number(NumberInput),
    ExactDecimal(ExactDecimal),
    InexactDecimal(super::inexact_decimal::InexactDecimal),
    ExactRectangular(Box<ExactRectangular>),
}

#[derive(Clone, Copy, Default)]
struct NumericMarks {
    maximum_digit: u32,
    separator: Option<usize>,
    real_slash: Option<usize>,
    imag_slash: Option<usize>,
    imaginary_suffix: bool,
    polar: bool,
}

impl Default for AtomPhase {
    fn default() -> Self {
        Self::Plain(NumericMarks::default())
    }
}

#[derive(Default)]
pub(super) struct Atom {
    // Count source spelling in UTF-16 units, including identifier escapes.
    units: u32,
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
                AtomPhase::InexactDecimal(decimal) => {
                    return match decimal.read(
                        &reader.source[start..reader.at],
                        &mut self.decoded,
                        reader,
                    )? {
                        Poll::Ready(Some(number)) => Ok(Poll::Ready(Datum::Number(number))),
                        Poll::Ready(None) => self.finish_general(reader, start),
                        Poll::Pending => Ok(Poll::Pending),
                    };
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
                AtomPhase::Plain(marks) => {
                    let first = self.units == 0;
                    let Some(c) = reader.peek()?.filter(|c| {
                        first
                            || !delimiter(*c)
                            || (*c == '#' && self.numeric_prefix && self.units % 2 == 0)
                    }) else {
                        let marks = *marks;
                        return self.finish(reader, start, &marks);
                    };
                    reader.take()?;
                    let body_start = first || self.numeric_prefix;
                    self.units += c.len_utf16() as u32;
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
                    if marks.imaginary_suffix {
                        marks.maximum_digit = 16;
                    } else if !(self.numeric_prefix || body_start && matches!(c, '+' | '-'))
                        && marks.maximum_digit < 16
                    {
                        match c {
                            '@' if marks.separator.is_none() => {
                                marks.separator = Some(reader.at - start - 1);
                                marks.polar = true;
                            }
                            '+' | '-'
                                if marks.polar
                                    && marks.separator == Some(reader.at - start - 2) => {}
                            '+' | '-' if marks.separator.is_none() => {
                                marks.separator = Some(reader.at - start - 1);
                            }
                            '/' if marks.separator.is_none() && marks.real_slash.is_none() => {
                                marks.real_slash = Some(reader.at - start - 1);
                            }
                            '/' if marks.separator.is_some() && marks.imag_slash.is_none() => {
                                marks.imag_slash = Some(reader.at - start - 1);
                            }
                            'i' | 'I' => marks.imaginary_suffix = true,
                            _ => {
                                marks.maximum_digit =
                                    marks.maximum_digit.max(c.to_digit(16).unwrap_or(16))
                            }
                        }
                    }
                    if c == '\\' {
                        self.phase = AtomPhase::Prefix;
                    } else {
                        if self.units as usize > super::MAX_IDENTIFIER_TOKEN {
                            let mut prefix = reader.source[start..reader.at].chars();
                            if self.units as usize
                                > super::token_unit_limit(prefix.next(), prefix.next())
                            {
                                return Err(token_limit());
                            }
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
                    self.units += c.len_utf16() as u32;
                    if self.units as usize > super::MAX_IDENTIFIER_TOKEN {
                        return Err(token_limit().at(reader.at));
                    }
                    if c == ';' {
                        let decoded = scalar
                            .finish()
                            .ok_or_else(|| reader.error("Invalid Unicode scalar"))?;
                        push_char(&mut self.decoded, decoded)?;
                        self.phase = AtomPhase::Plain(NumericMarks {
                            maximum_digit: 16,
                            ..Default::default()
                        });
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

    fn finish(
        &mut self,
        reader: &Reader<'_>,
        start: usize,
        marks: &NumericMarks,
    ) -> Result<Poll<Datum>> {
        let raw = &reader.source[start..reader.at];
        if raw.eq_ignore_ascii_case("#t") {
            return Ok(Poll::Ready(Datum::Boolean(true)));
        }
        if raw.eq_ignore_ascii_case("#f") {
            return Ok(Poll::Ready(Datum::Boolean(false)));
        }
        if raw.len() > 256 && marks.maximum_digit < 16 {
            if let Some(number) = NumberInput::new(raw, marks, reader)? {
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
        if let Some(decimal) = super::inexact_decimal::InexactDecimal::new(raw) {
            self.phase = AtomPhase::InexactDecimal(decimal);
            return Ok(Poll::Pending);
        }
        self.finish_general(reader, start)
    }

    fn finish_general(&mut self, reader: &Reader<'_>, start: usize) -> Result<Poll<Datum>> {
        let raw = &reader.source[start..reader.at];
        if let Some(n) = Number::parse_radix_with_resources(
            raw,
            reader.limits.exact_bits(),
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

struct RationalPart {
    start: usize,
    end: usize,
    slash: Option<NonZeroUsize>,
    negative: bool,
}

impl RationalPart {
    fn new(start: usize, end: usize, slash: Option<usize>, negative: bool) -> Option<Self> {
        // A component needs digits on both sides of a slash. Leave malformed
        // components with the general parser, including its diagnostic ordering.
        if start >= slash.unwrap_or(end) || slash.is_some_and(|i| i + 1 >= end) {
            return None;
        }
        Some(Self {
            start,
            end,
            slash: slash.and_then(NonZeroUsize::new),
            negative,
        })
    }

    fn digits(&self) -> core::ops::Range<usize> {
        self.start..self.slash.map(NonZeroUsize::get).unwrap_or(self.end)
    }
}

enum NumberShape {
    Scalar,
    FirstPart(RationalPart),
    UnitImaginary(bool),
    SecondPart(Number),
}

enum ComponentStage {
    Numerator,
    Denominator(num_bigint::BigInt),
    Reduction(Box<LiteralReduction>),
}

struct NumberInput {
    part: RationalPart,
    shape: NumberShape,
    polar: bool,
    radix: u32,
    exact: Option<bool>,
    digits: IntegerDigits,
    stage: ComponentStage,
}

impl NumberInput {
    fn new(raw: &str, atom: &NumericMarks, reader: &Reader<'_>) -> Result<Option<Self>> {
        use crate::number::NumericPrefix;
        let Some(prefix) = NumericPrefix::parse(raw, 10) else {
            return Ok(None);
        };
        let body = prefix.body.strip_prefix(['+', '-']).unwrap_or(prefix.body);
        let start = raw.len() - body.len();
        let body_end = raw.len() - usize::from(atom.imaginary_suffix);
        let first_end = atom.separator.unwrap_or(body_end);
        let Some(part) = RationalPart::new(
            start,
            first_end,
            atom.real_slash,
            prefix.body.starts_with('-'),
        ) else {
            return Ok(None);
        };
        if atom.maximum_digit >= prefix.radix
            || !char::from(raw.as_bytes()[start]).is_digit(prefix.radix)
        {
            return Ok(None);
        }
        let shape = match (atom.separator, atom.imaginary_suffix) {
            (None, false) => NumberShape::Scalar,
            (None, true) if body.len() != prefix.body.len() => {
                NumberShape::SecondPart(Number::integer(0))
            }
            (Some(index), true) if !atom.polar => {
                let negative = raw.as_bytes()[index] == b'-';
                if index + 1 == body_end {
                    NumberShape::UnitImaginary(negative)
                } else if let Some(imag) =
                    RationalPart::new(index + 1, body_end, atom.imag_slash, negative)
                {
                    NumberShape::FirstPart(imag)
                } else {
                    return Ok(None);
                }
            }
            (Some(index), false) if atom.polar => {
                let angle = &raw[index + 1..];
                let signed = angle.starts_with(['+', '-']);
                let Some(part) = RationalPart::new(
                    index + 1 + usize::from(signed),
                    body_end,
                    atom.imag_slash,
                    angle.starts_with('-'),
                ) else {
                    return Ok(None);
                };
                NumberShape::FirstPart(part)
            }
            _ => return Ok(None),
        };
        Number::charge_parse(raw, reader.budget, reader.cancellation)?;
        let digits = Self::digits(part.digits().len(), prefix.radix, reader)?;
        Ok(Some(Self {
            part,
            shape,
            polar: atom.polar,
            radix: prefix.radix,
            exact: prefix.exact,
            digits,
            stage: ComponentStage::Numerator,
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

    fn finish_part(
        &mut self,
        reader: &Reader<'_>,
        value: num_rational::BigRational,
    ) -> Result<Poll<Datum>> {
        let part = Number::finish_real(
            value,
            reader.limits.exact_bits(),
            self.exact,
            self.part.negative,
        )?;
        let value = match core::mem::replace(&mut self.shape, NumberShape::Scalar) {
            NumberShape::Scalar => part,
            NumberShape::SecondPart(radius) if self.polar => {
                Number::finish_polar(radius, part, self.exact, reader.budget, reader.cancellation)?
            }
            NumberShape::SecondPart(real) => Number::rectangular(real, part)?,
            NumberShape::UnitImaginary(negative) => {
                let imag = Number::parse_real(
                    if negative { "-1" } else { "+1" },
                    self.radix,
                    self.exact,
                    reader.limits.exact_bits(),
                    reader.budget,
                    reader.cancellation,
                )?;
                Number::rectangular(part, imag)?
            }
            NumberShape::FirstPart(next) => {
                self.digits = Self::digits(next.digits().len(), self.radix, reader)?;
                self.part = next;
                self.shape = NumberShape::SecondPart(part);
                self.stage = ComponentStage::Numerator;
                return Ok(Poll::Pending);
            }
        };
        Ok(Poll::Ready(Datum::Number(value)))
    }

    fn read(&mut self, reader: &Reader<'_>, raw: &str) -> Result<Poll<Datum>> {
        use num_bigint::{BigInt, Sign};
        use num_rational::BigRational;
        if let Some(token) = reader.cancellation {
            token.check()?;
        }
        if let ComponentStage::Reduction(state) = &mut self.stage {
            let Poll::Ready(value) = state.advance()? else {
                return Ok(Poll::Pending);
            };
            return self.finish_part(reader, value);
        }
        let Poll::Ready(magnitude) = self.digits.read(&raw.as_bytes()[self.part.digits()])? else {
            return Ok(Poll::Pending);
        };
        let negative = self.part.negative && matches!(self.stage, ComponentStage::Numerator);
        let integer =
            BigInt::from_biguint(if negative { Sign::Minus } else { Sign::Plus }, magnitude);
        if let Some(slash) = self.part.slash.take() {
            self.part.start = slash.get() + 1;
            self.digits = Self::digits(self.part.digits().len(), self.radix, reader)?;
            self.stage = ComponentStage::Denominator(integer);
            return Ok(Poll::Pending);
        }
        let rational = match core::mem::replace(&mut self.stage, ComponentStage::Numerator) {
            ComponentStage::Numerator => BigRational::from_integer(integer),
            ComponentStage::Denominator(numerator) => {
                if integer.sign() == Sign::NoSign {
                    return Err(Error::try_message(
                        ErrorKind::Reader,
                        "Invalid number syntax",
                    ));
                }
                match Reduction::new(numerator, integer)? {
                    Reduction::Ready(value) => value,
                    Reduction::Pending(state) => {
                        self.stage = ComponentStage::Reduction(state);
                        return Ok(Poll::Pending);
                    }
                }
            }
            ComponentStage::Reduction(_) => unreachable!(),
        };
        self.finish_part(reader, rational)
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
            let mut prefix = reader.source[start + 2..reader.at].chars();
            if self.units > super::token_unit_limit(prefix.next(), prefix.next()) {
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
