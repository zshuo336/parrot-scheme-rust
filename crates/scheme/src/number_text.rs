mod radix;
pub(crate) use radix::RadixText;

use crate::{Error, Result};
use alloc::{string::String, vec::Vec};
use num_bigint::{BigInt, Sign};
use num_traits::ToPrimitive;

fn allocation() -> Error {
    Error::allocation_failed("Number text allocation failed")
}

pub(crate) fn join(parts: &[&str]) -> Result<String> {
    let len = parts
        .iter()
        .try_fold(0usize, |len, part| len.checked_add(part.len()))
        .ok_or_else(allocation)?;
    let mut text = String::new();
    text.try_reserve_exact(len).map_err(|_| allocation())?;
    for &part in parts {
        text.push_str(part);
    }
    Ok(text)
}

pub(crate) struct DecimalDigits {
    limbs: Vec<u32>,
    cursor: usize,
    remainder: u64,
    negative: bool,
    bytes: Vec<u8>,
}

impl DecimalDigits {
    pub(crate) fn new(value: &BigInt, poll: &mut impl FnMut() -> Result<()>) -> Result<Self> {
        let digits = value.magnitude().iter_u32_digits();
        let mut limbs = Vec::new();
        limbs
            .try_reserve_exact(digits.len())
            .map_err(|_| allocation())?;
        for (i, digit) in digits.enumerate() {
            if i % 256 == 0 {
                poll()?;
            }
            limbs.push(digit);
        }
        let negative = value.sign() == Sign::Minus;
        let bits = usize::try_from(value.bits()).map_err(|_| allocation())?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(bits / 3 + 1 + usize::from(negative))
            .map_err(|_| allocation())?;
        if limbs.is_empty() {
            bytes.push(b'0');
        }
        Ok(Self {
            cursor: limbs.len(),
            limbs,
            remainder: 0,
            negative,
            bytes,
        })
    }

    pub(crate) fn advance(
        &mut self,
        poll: &mut impl FnMut() -> Result<()>,
    ) -> Result<Option<String>> {
        // Long division by 10^9 can resume in the middle of a pass over the base-2^32 limbs.
        let mut remaining = 16_384;
        while self.cursor > 0 && remaining > 0 {
            poll()?;
            let count = self.cursor.min(remaining).min(256);
            let start = self.cursor - count;
            for limb in self.limbs[start..self.cursor].iter_mut().rev() {
                let dividend = (self.remainder << 32) | u64::from(*limb);
                *limb = (dividend / 1_000_000_000) as u32;
                self.remainder = dividend % 1_000_000_000;
            }
            self.cursor = start;
            remaining -= count;
            if self.cursor == 0 {
                while self.limbs.last() == Some(&0) {
                    self.limbs.pop();
                }
                for _ in 0..9 {
                    self.bytes.push(b'0' + (self.remainder % 10) as u8);
                    self.remainder /= 10;
                    if self.remainder == 0 && self.limbs.is_empty() {
                        break;
                    }
                }
                self.cursor = self.limbs.len();
            }
        }
        if self.cursor != 0 {
            return Ok(None);
        }
        if self.negative {
            self.bytes.push(b'-');
        }
        self.bytes.reverse();
        Ok(Some(
            String::from_utf8(core::mem::take(&mut self.bytes)).expect("decimal digits are ASCII"),
        ))
    }
}

enum AfterDigits {
    Finish,
    Denominator(crate::heap::Value),
    PrecisionFor(crate::heap::Value),
}

pub(crate) struct DecimalText {
    digits: DecimalDigits,
    after: AfterDigits,
    result: Vec<char>,
}

impl DecimalText {
    pub(crate) fn new(
        vm: &crate::Vm,
        number: &num_rational::BigRational,
        source: &crate::heap::Value,
    ) -> Result<Self> {
        Ok(Self {
            digits: DecimalDigits::new(number.numer(), &mut || vm.charge_work(0))?,
            after: if number.is_integer() {
                AfterDigits::Finish
            } else {
                AfterDigits::Denominator(source.clone())
            },
            result: Vec::new(),
        })
    }

    pub(crate) fn precision(
        vm: &crate::Vm,
        number: &crate::heap::Value,
        width: &BigInt,
    ) -> Result<Self> {
        Ok(Self {
            digits: DecimalDigits::new(width, &mut || vm.charge_work(0))?,
            after: AfterDigits::PrecisionFor(number.clone()),
            result: Vec::new(),
        })
    }

    pub(crate) fn root(&self) -> Option<&crate::heap::Value> {
        match &self.after {
            AfterDigits::Denominator(source) | AfterDigits::PrecisionFor(source) => Some(source),
            AfterDigits::Finish => None,
        }
    }

    pub(crate) fn advance(&mut self, vm: &mut crate::Vm) -> Result<Option<crate::heap::Value>> {
        let Some(text) = self.digits.advance(&mut || vm.charge_work(0))? else {
            return Ok(None);
        };
        let after = core::mem::replace(&mut self.after, AfterDigits::Finish);
        let text = if let AfterDigits::PrecisionFor(source) = &after {
            vm.number_ref(source)?.write_body_checked(
                10,
                Some(crate::decimal::Precision::Wide(&text)),
                &mut |work, allocation| crate::runtime_costs::reserve(vm, work, allocation),
            )?
        } else {
            text
        };
        let separator = usize::from(matches!(after, AfterDigits::Denominator(_)));
        self.result
            .try_reserve_exact(text.len() + separator)
            .map_err(|_| allocation())?;
        self.result.extend(text.bytes().map(char::from));
        if let AfterDigits::Denominator(source) = after {
            self.result.push('/');
            let crate::Number::Exact(number) = vm.number_ref(&source)? else {
                unreachable!("immutable exact number")
            };
            self.digits = DecimalDigits::new(number.denom(), &mut || vm.charge_work(0))?;
            return Ok(None);
        }
        vm.heap
            .alloc(crate::heap::Object::String(
                core::mem::take(&mut self.result),
                true,
            ))
            .map(Some)
    }
}

pub(super) fn integer(
    value: &BigInt,
    radix: u32,
    poll: &mut impl FnMut() -> Result<()>,
) -> Result<String> {
    let magnitude = value.magnitude();
    let bits = usize::try_from(magnitude.bits()).map_err(|_| allocation())?;
    let digit_bits = match radix {
        2 => 1,
        8 => 3,
        10 => 0,
        16 => 4,
        _ => {
            return Err(Error::try_message(
                crate::ErrorKind::Assertion,
                "Invalid numeric radix",
            ));
        }
    };
    if radix == 10 && bits > 64 {
        let mut digits = DecimalDigits::new(value, poll)?;
        loop {
            if let Some(text) = digits.advance(poll)? {
                return Ok(text);
            }
        }
    }
    let limit = if radix == 10 {
        bits / 3 + 1
    } else {
        bits.div_ceil(digit_bits).max(1)
    };
    let sign = value.sign() == Sign::Minus;
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(
            limit
                .checked_add(usize::from(sign))
                .ok_or_else(allocation)?,
        )
        .map_err(|_| allocation())?;
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    if let Some(mut n) = magnitude.to_u64() {
        let base = u64::from(radix);
        loop {
            bytes.push(DIGITS[(n % base) as usize]);
            n /= base;
            if n == 0 {
                break;
            }
        }
    } else {
        let mut carry = 0u64;
        let mut available = 0;
        for (i, limb) in magnitude.iter_u32_digits().enumerate() {
            if i % 256 == 0 {
                poll()?;
            }
            carry |= u64::from(limb) << available;
            available += 32;
            while available >= digit_bits && bytes.len() < limit {
                bytes.push(DIGITS[(carry & u64::from(radix - 1)) as usize]);
                carry >>= digit_bits;
                available -= digit_bits;
            }
        }
        if bytes.len() < limit {
            bytes.push(DIGITS[carry as usize]);
        }
    }
    if sign {
        bytes.push(b'-');
    }
    bytes.reverse();
    Ok(String::from_utf8(bytes).expect("radix digits are ASCII"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use num_traits::One;

    #[test]
    fn wide_decimal_format_resumes_across_collection_and_recovers_after_cancel() {
        use crate::{ErrorKind, RunState, Vm};
        let mut vm = Vm::default();
        vm.eval("(define answer 'untouched)").unwrap();
        let numerator = -((BigInt::one() << 12000usize) + 1u8);
        let denominator = BigInt::one() << 11000usize;
        for (input, expected) in [
            (
                alloc::format!("#x{}", numerator.to_str_radix(16)),
                numerator.to_str_radix(10),
            ),
            (
                alloc::format!("#x1/{}", denominator.to_str_radix(16)),
                alloc::format!("1/{denominator}"),
            ),
            (
                alloc::format!(
                    "#x{}/{}",
                    numerator.to_str_radix(16),
                    denominator.to_str_radix(16)
                ),
                alloc::format!("{numerator}/{denominator}"),
            ),
        ] {
            vm.eval("(set! answer 'untouched)").unwrap();
            // Multiplication constructs a temporary numeric object outside the constant pool.
            let program = alloc::format!("(set! answer (number->string (* 1 {input})))");
            vm.start(&program).unwrap();
            for _ in 0..60 {
                if vm
                    .native_work
                    .as_ref()
                    .is_some_and(|work| work.name() == "number->string")
                {
                    break;
                }
                assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
            }
            assert!(
                vm.native_work
                    .as_ref()
                    .is_some_and(|work| work.name() == "number->string")
            );
            vm.try_collect_garbage().unwrap();
            assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
            vm.cancel();
            assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
            assert_eq!(vm.eval("answer").unwrap().values, ["untouched"]);
            vm.start(&program).unwrap();
            let mut slices = 0;
            loop {
                if vm
                    .native_work
                    .as_ref()
                    .is_some_and(|work| work.name() == "number->string")
                {
                    slices += 1;
                    vm.try_collect_garbage().unwrap();
                }
                if let RunState::Complete(_) = vm.run_slice(1).unwrap() {
                    break;
                }
            }
            assert!(slices > 1);
            assert_eq!(
                vm.eval("answer").unwrap().values,
                [alloc::format!("\"{expected}\"")]
            );
        }
    }

    #[test]
    fn all_supported_radices_match_bigint_across_limb_and_decimal_boundaries() {
        for width in [
            0, 1, 8, 27, 31, 32, 33, 63, 64, 65, 95, 96, 127, 128, 129, 255, 1024, 8192,
        ] {
            let base = BigInt::one() << width as usize;
            for v in [
                &base - 1,
                base.clone(),
                &base + 1,
                &base / 3,
                &base + (&base / 3),
            ] {
                for value in [v.clone(), -v] {
                    for radix in [2, 8, 10, 16] {
                        assert_eq!(
                            integer(&value, radix, &mut || Ok(())).unwrap(),
                            value.to_str_radix(radix)
                        );
                    }
                }
            }
        }
        for exp in [9, 18, 27, 36, 45, 90] {
            let base = BigInt::from(10u32).pow(exp);
            for v in [&base - 1, base.clone(), &base + 1] {
                assert_eq!(integer(&v, 10, &mut || Ok(())).unwrap(), v.to_str_radix(10));
            }
        }
    }

    #[test]
    fn large_integer_conversion_observes_cancel_during_conversion() {
        let n = (BigInt::one() << 40000usize) - 1;
        for radix in [2, 8, 10, 16] {
            let mut polls = 0;
            let result = integer(&n, radix, &mut || {
                polls += 1;
                if polls == if radix == 10 { 8 } else { 3 } {
                    return Err(Error::new(
                        crate::ErrorKind::Cancelled,
                        "cancelled conversion",
                    ));
                }
                Ok(())
            });
            assert_eq!(result.unwrap_err().kind, crate::ErrorKind::Cancelled);
            assert_eq!(
                integer(&n, radix, &mut || Ok(())).unwrap(),
                n.to_str_radix(radix)
            );
        }
    }
}
