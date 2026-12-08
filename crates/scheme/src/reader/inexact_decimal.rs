use super::{Number, Reader, Result};
use crate::number::{NumericPrefix, decimal_exponent_marker};
use alloc::string::String;
use core::{fmt::Write, task::Poll};

// A binary64 rounding boundary is a dyadic with at most 54 coefficient
// bits and at most 1075 decimal places. Its terminating decimal has fewer
// than 800 significant digits (54 bits times 5^1075 for the numerator).
// With 800 digits retained, a nonzero suffix can only distinguish an
// exact boundary from a value on its far side.
const KEPT_DIGITS: usize = 800;

#[derive(Default)]
pub(super) struct InexactDecimal {
    cursor: usize,
    negative: bool,
    digits: usize,
    point: Option<usize>,
    first: Option<(usize, usize)>,
    sticky: bool,
    exponent_start: Option<usize>,
    exponent: i32,
    exponent_negative: bool,
    exponent_digits: bool,
}

impl InexactDecimal {
    pub(super) fn new(raw: &str) -> Option<Self> {
        if raw.len() < 2048 {
            return None;
        }
        let prefix = NumericPrefix::parse(raw, 10)?;
        if prefix.radix != 10 || prefix.exact == Some(true) {
            return None;
        }
        let unsigned = prefix.body.strip_prefix(['+', '-']).unwrap_or(prefix.body);
        if !unsigned.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
            return None;
        }
        Some(Self {
            cursor: raw.len() - unsigned.len(),
            negative: prefix.body.starts_with('-'),
            ..Self::default()
        })
    }

    fn scan(&mut self, byte: u8) -> bool {
        if let Some(start) = self.exponent_start {
            if byte.is_ascii_digit() {
                self.exponent_digits = true;
                // A compensating mantissa fits in one token. Beyond that length
                // and the binary64 decimal range only zero or infinity is possible.
                let limit = super::MAX_NUMERIC_TOKEN as i32 + 1024;
                self.exponent = (self.exponent * 10 + i32::from(byte - b'0')).min(limit);
            } else if self.cursor == start && matches!(byte, b'-' | b'+') {
                self.exponent_negative = byte == b'-';
            } else {
                return false;
            }
        } else if byte.is_ascii_digit() {
            if byte != b'0' {
                let (_, first) = *self.first.get_or_insert((self.cursor, self.digits));
                self.sticky |= self.digits - first >= KEPT_DIGITS;
            }
            self.digits += 1;
        } else if byte == b'.' && self.point.is_none() {
            self.point = Some(self.digits);
        } else if decimal_exponent_marker(byte) {
            self.exponent_start = Some(self.cursor + 1);
        } else {
            return false;
        }
        true
    }

    pub(super) fn read(
        &mut self,
        raw: &str,
        scratch: &mut String,
        reader: &Reader<'_>,
    ) -> Result<Poll<Option<Number>>> {
        for &byte in &raw.as_bytes()[self.cursor..raw.len().min(self.cursor + 256)] {
            if !self.scan(byte) {
                return Ok(Poll::Ready(None));
            }
            self.cursor += 1;
        }
        if self.cursor != raw.len() {
            return Ok(Poll::Pending);
        }
        if self.digits == 0
            || (self.point.is_none() && self.exponent_start.is_none())
            || (self.exponent_start.is_some() && !self.exponent_digits)
        {
            return Ok(Poll::Ready(None));
        }
        Number::charge_parse(raw, reader.budget, reader.cancellation)?;
        let Some((offset, leading)) = self.first else {
            return Ok(Poll::Ready(Some(Number::Inexact(if self.negative {
                -0.0
            } else {
                0.0
            }))));
        };
        let kept = KEPT_DIGITS.min(self.digits - leading);
        let exponent = if self.exponent_negative {
            -self.exponent
        } else {
            self.exponent
        };
        let scale = exponent + self.point.unwrap_or(self.digits) as i32 - (leading + kept) as i32;
        // The lexer has already reserved room for the entire validated ASCII token.
        scratch.clear();
        if self.negative {
            scratch.push('-');
        }
        for byte in raw[offset..].bytes().filter(|&b| b != b'.').take(kept) {
            scratch.push(char::from(byte));
        }
        if self.sticky {
            scratch.push('1');
        }
        write!(scratch, "e{}", scale - i32::from(self.sticky)).expect("reserved decimal buffer");
        let nearest = scratch.parse::<f64>().expect("validated decimal literal");
        Ok(Poll::Ready(Some(Number::Inexact(nearest))))
    }
}

#[cfg(test)]
mod tests {
    use crate::{Cancellation, Datum, DatumReader, ErrorKind, Limits, Number, Vm};
    use alloc::format;
    use core::{num::NonZeroUsize, task::Poll};

    #[test]
    fn inexact_decimal_slices_preserve_halfway_values_and_signed_zero() {
        use num_bigint::BigInt;
        // The smallest rounding boundary is 2^-1075, or 5^1075 times 10^-1075.
        let midpoint = BigInt::from(5u8).pow(1075);
        for (offset, expected) in [(-1_i32, 0_u64), (0, 0), (1, 1)] {
            let scaled = &midpoint * BigInt::from(10u8).pow(2300) + offset;
            for negative in [false, true] {
                let sign = if negative { "-" } else { "" };
                let token = format!("#i{sign}{scaled}d-3375");
                let mut reader = DatumReader::new("round.ss", &token, Limits::default()).unwrap();
                let mut calls = 0;
                let result = loop {
                    calls += 1;
                    if let Poll::Ready(Some(value)) = reader.read_slice(NonZeroUsize::MIN).unwrap()
                    {
                        break value;
                    }
                };
                assert!(calls > token.len() / 256 + 2);
                let Datum::Number(Number::Inexact(value)) = result.value else {
                    panic!()
                };
                assert_eq!(value.to_bits(), expected | (u64::from(negative) << 63));
                assert_eq!(
                    (result.span.start_byte, result.span.end_byte),
                    (0, token.len())
                );
                assert!(reader.read_next().unwrap().is_none());
            }
        }
    }
    #[test]
    fn inexact_decimal_cancel_after_lexing_releases_submission_and_preserves_vm() {
        let mut vm = Vm::default();
        vm.eval("(define retained 41)").unwrap();
        let token = Cancellation::default();
        vm.set_cancellation(token.clone()).unwrap();
        let source = format!("(set! retained 0) -0.{}1", "0".repeat(32000));
        let mut submission = vm.prepare_named("cancel.ss", &source).unwrap();
        // The preceding form and 126 lexical chunks finish before this point.
        assert!(
            submission
                .read_slice(NonZeroUsize::new(150).unwrap())
                .unwrap()
                .is_pending()
        );
        token.cancel();
        assert_eq!(
            submission.read_slice(NonZeroUsize::MIN).unwrap_err().kind,
            ErrorKind::Cancelled
        );
        while submission.discard_slice(NonZeroUsize::MIN).is_pending() {}
        drop(submission);
        vm.set_cancellation(Cancellation::default()).unwrap();
        vm.try_collect_garbage().unwrap();
        assert_eq!(vm.eval("(+ retained 1)").unwrap().values, ["42"]);
    }
}
