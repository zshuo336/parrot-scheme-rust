use super::{Number, Reader, Result};
use crate::{
    integer_input::read_decimal,
    number::{LiteralReduction, NumericPrefix, Reduction},
    runtime_costs,
};
use alloc::boxed::Box;
use core::task::Poll;
use num_bigint::{BigInt, BigUint, Sign};
use num_rational::BigRational;

enum Phase {
    Scan,
    ScanWidth { start: usize, value: u64 },
    Numerator,
    Denominator(BigInt),
    Reduction(Box<LiteralReduction>),
}

pub(super) struct ExactDecimal {
    body_start: usize,
    digits_start: usize,
    cursor: usize,
    digits: usize,
    leading_zeros: usize,
    trailing_zeros: usize,
    point: Option<usize>,
    exponent_start: Option<usize>,
    exponent_negative: bool,
    exponent_digits: usize,
    exponent: Option<i64>,
    width: Option<core::num::NonZeroU64>,
    scale: i32,
    phase: Phase,
    magnitude: BigUint,
}

impl ExactDecimal {
    pub(super) fn new(raw: &str) -> Option<Self> {
        let prefix = NumericPrefix::parse(raw, 10)?;
        if prefix.exact != Some(true) || prefix.radix != 10 {
            return None;
        }
        let body_start = raw.len() - prefix.body.len();
        Self::from_body(raw, body_start)
    }

    pub(super) fn from_body(raw: &str, body_start: usize) -> Option<Self> {
        let body = &raw[body_start..];
        let digits = body.strip_prefix(['+', '-']).unwrap_or(body);
        if !digits.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
            return None;
        }
        // Compact exponent notation can expand to thousands of digits.
        if raw.len() <= 256
            && !digits
                .split_once(['e', 'E', 's', 'S', 'f', 'F', 'd', 'D', 'l', 'L'])
                .is_some_and(|(_, exp)| {
                    exp.trim_start_matches(['+', '-'])
                        .trim_start_matches('0')
                        .len()
                        >= 3
                })
        {
            return None;
        }
        let digits_start = raw.len() - digits.len();
        Some(Self {
            body_start,
            digits_start,
            cursor: digits_start,
            digits: 0,
            leading_zeros: 0,
            trailing_zeros: 0,
            point: None,
            exponent_start: None,
            exponent_negative: false,
            exponent_digits: 0,
            exponent: Some(0),
            width: None,
            scale: 0,
            phase: Phase::Scan,
            magnitude: BigUint::ZERO,
        })
    }

    // Return false for compound or malformed forms. The caller then uses the
    // general parser, which owns their diagnostic and resource-charge ordering.
    fn scan_byte(&mut self, byte: u8) -> bool {
        if let Phase::ScanWidth { value, .. } = &mut self.phase {
            if !byte.is_ascii_digit() {
                return false;
            }
            *value = value
                .saturating_mul(10)
                .saturating_add(u64::from(byte - b'0'));
            return true;
        }
        if byte == b'|' {
            self.phase = Phase::ScanWidth {
                start: self.cursor + 1,
                value: 0,
            };
        } else if let Some(start) = self.exponent_start {
            if self.cursor == start && matches!(byte, b'+' | b'-') {
                self.exponent_negative = byte == b'-';
            } else if byte.is_ascii_digit() {
                self.exponent_digits += 1;
                let digit = i64::from(byte - b'0');
                self.exponent = self.exponent.and_then(|n| n.checked_mul(10)).and_then(|n| {
                    n.checked_add(if self.exponent_negative {
                        -digit
                    } else {
                        digit
                    })
                });
            } else {
                return false;
            }
        } else if byte.is_ascii_digit() {
            if byte == b'0' {
                self.leading_zeros += usize::from(self.digits == self.leading_zeros);
                self.trailing_zeros += 1;
            } else {
                self.trailing_zeros = 0;
            }
            self.digits += 1;
        } else if byte == b'.' && self.point.is_none() {
            self.point = Some(self.digits);
        } else if crate::number::decimal_exponent_marker(byte) {
            self.exponent_start = Some(self.cursor + 1);
        } else {
            return false;
        }
        true
    }

    fn scan(&mut self, raw: &str, reader: &Reader<'_>) -> Result<Poll<Option<Number>>> {
        for &byte in &raw.as_bytes()[self.cursor..(self.cursor + 256).min(raw.len())] {
            if !self.scan_byte(byte) {
                return Ok(Poll::Ready(None));
            }
            self.cursor += 1;
        }
        if self.cursor < raw.len() {
            return Ok(Poll::Pending);
        }
        let suffix = match self.phase {
            Phase::ScanWidth { start, value } => Some((start, value)),
            _ => None,
        };
        if self.digits == 0
            || (self.point.is_none() && self.exponent_start.is_none() && suffix.is_none())
            || suffix.is_some_and(|(start, _)| start == raw.len())
            || (self.exponent_start.is_some() && self.exponent_digits == 0)
        {
            return Ok(Poll::Ready(None));
        }
        // A prefixed scalar owns the token charge. The enclosing rectangular
        // reader has already charged its entire token before reading either part.
        if self.body_start != 0 {
            Number::charge_parse(raw, reader.budget, reader.cancellation)?;
        }
        let body_end = if let Some((start, width)) = suffix {
            // Charge only after the complete grammar is known, as in the scalar parser.
            crate::number::charge_mantissa_width(
                raw.len() - start,
                reader.budget,
                reader.cancellation,
            )?;
            let Some(width) = core::num::NonZeroU64::new(width) else {
                return Ok(Poll::Ready(Some(Number::integer(0))));
            };
            self.width = Some(width);
            start - 1
        } else {
            raw.len()
        };
        let significant = self.digits - self.leading_zeros;
        if significant == 0 {
            return Ok(Poll::Ready(Some(Number::integer(0))));
        }
        let body_len = (body_end - self.body_start) as u64;
        runtime_costs::integer_bits(body_len * 4, reader.budget, reader.cancellation)?;
        let fraction = self.digits - self.point.unwrap_or(self.digits);
        self.scale = crate::number::input_decimal_scale(fraction, self.exponent)?;
        crate::number::check_decimal_order(significant, self.scale, reader.limits.exact_bits())?;
        runtime_costs::integer_bits(
            (body_len + u64::from(self.scale.unsigned_abs())) * 4,
            reader.budget,
            reader.cancellation,
        )?;
        runtime_costs::integer_bits(self.digits as u64 * 4, reader.budget, reader.cancellation)?;
        if self.scale > 0 {
            let common = self.trailing_zeros.min(self.scale as usize);
            self.digits -= common;
            self.scale -= common as i32;
        }
        self.cursor = 0;
        self.phase = Phase::Numerator;
        Ok(Poll::Pending)
    }

    pub(super) fn read(&mut self, raw: &str, reader: &Reader<'_>) -> Result<Poll<Option<Number>>> {
        if let Some(cancel) = reader.cancellation {
            cancel.check()?;
        }
        let rational = match &mut self.phase {
            Phase::Reduction(state) => match state.advance()? {
                Poll::Pending => return Ok(Poll::Pending),
                Poll::Ready(value) => value,
            },
            Phase::Scan | Phase::ScanWidth { .. } => return self.scan(raw, reader),
            Phase::Numerator => {
                let significant = self.digits - self.leading_zeros;
                let zeros = if self.scale < 0 {
                    self.scale.unsigned_abs() as usize
                } else {
                    0
                };
                let digit = |offset| {
                    if offset >= significant {
                        b'0'
                    } else {
                        let index = self.leading_zeros + offset;
                        let skip_point =
                            usize::from(self.point.is_some_and(|point| index >= point));
                        raw.as_bytes()[self.digits_start + index + skip_point]
                    }
                };
                let Poll::Ready(value) = read_decimal(
                    significant + zeros,
                    digit,
                    &mut self.cursor,
                    &mut self.magnitude,
                )?
                else {
                    return Ok(Poll::Pending);
                };
                let sign = if raw.as_bytes()[self.body_start] == b'-' {
                    Sign::Minus
                } else {
                    Sign::Plus
                };
                let n = BigInt::from_biguint(sign, value);
                if self.scale > 0 {
                    self.cursor = 0;
                    self.phase = Phase::Denominator(n);
                    return Ok(Poll::Pending);
                }
                BigRational::from_integer(n)
            }
            Phase::Denominator(_) => {
                let Poll::Ready(denominator) = read_decimal(
                    self.scale as usize + 1,
                    |i| if i == 0 { b'1' } else { b'0' },
                    &mut self.cursor,
                    &mut self.magnitude,
                )?
                else {
                    return Ok(Poll::Pending);
                };
                let Phase::Denominator(n) = core::mem::replace(&mut self.phase, Phase::Scan) else {
                    unreachable!()
                };
                match Reduction::new(n, BigInt::from(denominator))? {
                    Reduction::Ready(r) => r,
                    Reduction::Pending(state) => {
                        self.phase = Phase::Reduction(state);
                        return Ok(Poll::Pending);
                    }
                }
            }
        };
        let value = match self.width {
            Some(width) => crate::decimal::round_input(
                rational,
                width.get(),
                true,
                reader.limits.exact_bits(),
                reader.budget,
                reader.cancellation,
            )?,
            None => Number::Exact(rational),
        };
        Ok(Poll::Ready(Some(
            value.bounded(reader.limits.exact_bits())?,
        )))
    }
}
