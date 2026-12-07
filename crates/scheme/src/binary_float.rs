//! Direct rounding of a borrowed exact number without temporary big integers.
use core::cmp::Ordering;
use core::iter::{once, repeat_n};
use num_bigint::{BigUint, Sign};
use num_rational::BigRational;
use num_traits::{ToPrimitive, Zero};

// Align the leading bit to bit 63. The discarded part is less than one unit.
fn leading_word(value: &BigUint) -> u64 {
    let mut words = value.iter_u64_digits().rev();
    let first = words.next().expect("nonzero magnitude");
    let pad = first.leading_zeros();
    if pad == 0 {
        first
    } else {
        (first << pad) | (words.next().unwrap_or(0) >> (64 - pad))
    }
}

// Stream value * multiplier * 2^shift in little-endian order, including the carries.
fn product_words(value: &BigUint, multiplier: u64, shift: u32) -> impl Iterator<Item = u64> + '_ {
    let mut product_carry = 0;
    let mut shift_carry = 0;
    let words = value.iter_u64_digits().chain(once(0)).map(move |word| {
        let product = u128::from(word) * u128::from(multiplier) + product_carry;
        product_carry = product >> 64;
        product as u64
    });
    repeat_n(0, (shift / 64) as usize).chain(words.chain(once(0)).map(move |word| {
        let shifted = (u128::from(word) << (shift % 64)) | shift_carry;
        shift_carry = shifted >> 64;
        shifted as u64
    }))
}

// Compare n/d with multiplier * 2^shift, retaining only the highest unequal limb.
fn compare_dyadic(n: &BigUint, d: &BigUint, multiplier: u64, shift: i32) -> Ordering {
    let mut left = product_words(n, 1, (-shift).max(0) as u32);
    let mut right = product_words(d, multiplier, shift.max(0) as u32);
    let mut result = Ordering::Equal;
    loop {
        let (a, b) = (left.next(), right.next());
        if a.is_none() && b.is_none() {
            return result;
        }
        result = a.unwrap_or(0).cmp(&b.unwrap_or(0)).then(result);
    }
}

fn magnitude_bits(n: &BigUint, d: &BigUint, fraction: u32, max_exponent: i32) -> u64 {
    let min_exponent = 1 - max_exponent;
    let infinity = ((2 * max_exponent + 1) as u64) << fraction;
    if d.is_zero() {
        return if n.is_zero() {
            infinity | (1 << (fraction - 1))
        } else {
            infinity
        };
    }
    let delta = i128::from(n.bits()) - i128::from(d.bits());
    if n.is_zero() || delta < i128::from(min_exponent - fraction as i32 - 1) {
        return 0;
    }
    if delta > i128::from(max_exponent + 1) {
        return infinity;
    }
    let delta = delta as i32;
    let a = leading_word(n);
    let b = leading_word(d);
    let normalized = a.cmp(&b).then_with(|| compare_dyadic(n, d, 1, delta));
    let exponent = delta - i32::from(normalized.is_lt());
    if exponent > max_exponent {
        return infinity;
    }
    let binade = exponent.max(min_exponent);
    let spacing = binade - fraction as i32;
    let scale = delta - spacing + 1;
    let scaled = u128::from(a) << scale;
    let lower = ((scaled / u128::from(b)) >> 1) as u64;
    let midpoint = 2 * lower + 1;
    let threshold = u128::from(midpoint) * u128::from(b);

    // Truncating the top words can perturb the two sides by less than 2^scale
    // and midpoint respectively. The quotient error is far below half a ULP
    // (scale <= 54 and b >= 2^63), so rounding selects lower or lower + 1.
    let comparison = if scaled.abs_diff(threshold) < (1u128 << scale).max(u128::from(midpoint)) {
        compare_dyadic(n, d, midpoint, spacing - 1)
    } else {
        scaled.cmp(&threshold)
    };
    let up = comparison.is_gt() || (comparison.is_eq() && lower & 1 != 0);
    (((binade - min_exponent) as u64) << fraction) + lower + u64::from(up)
}

pub(crate) fn binary64(value: &BigRational) -> f64 {
    if value.numer().bits() <= 53 && value.denom().bits() <= 53 {
        return value.numer().to_i64().unwrap() as f64 / value.denom().to_i64().unwrap() as f64;
    }
    let sign = (value.numer().sign() == Sign::Minus) ^ (value.denom().sign() == Sign::Minus);
    let bits = magnitude_bits(
        value.numer().magnitude(),
        value.denom().magnitude(),
        52,
        1023,
    );
    f64::from_bits((u64::from(sign) << 63) | bits)
}

pub(crate) fn exact_single_bits(value: &BigRational) -> u32 {
    let sign = (value.numer().sign() == Sign::Minus) ^ (value.denom().sign() == Sign::Minus);
    let bits = magnitude_bits(
        value.numer().magnitude(),
        value.denom().magnitude(),
        23,
        127,
    );
    (u32::from(sign) << 31) | bits as u32
}
