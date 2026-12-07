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

// Compare n * left_factor with d * right_factor * 2^shift, retaining only the highest unequal limb.
fn compare_products(
    n: &BigUint,
    left_factor: u64,
    d: &BigUint,
    right_factor: u64,
    shift: i32,
) -> Ordering {
    let mut left = product_words(n, left_factor, (-shift).max(0) as u32);
    let mut right = product_words(d, right_factor, shift.max(0) as u32);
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
    let normalized = a.cmp(&b).then_with(|| compare_products(n, 1, d, 1, delta));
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
        compare_products(n, 1, d, midpoint, spacing - 1)
    } else {
        scaled.cmp(&threshold)
    };
    let up = comparison.is_gt() || (comparison.is_eq() && lower & 1 != 0);
    (((binade - min_exponent) as u64) << fraction) + lower + u64::from(up)
}

/// Compare an exact rational with a finite, nonzero binary64 directly on its limbs.
pub(crate) fn compare_finite(value: &BigRational, other: f64) -> Ordering {
    debug_assert!(other.is_finite() && other != 0.0);
    let numerator = value.numer().magnitude();
    let denominator = value.denom().magnitude();
    if numerator.is_zero() {
        return if other.is_sign_negative() {
            Ordering::Greater
        } else {
            Ordering::Less
        };
    }
    let negative = (value.numer().sign() == Sign::Minus) != (value.denom().sign() == Sign::Minus);
    if negative != other.is_sign_negative() {
        return if negative {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }
    let bits = other.abs().to_bits();
    let field = (bits >> 52) as i32;
    let significand = (bits & ((1 << 52) - 1)) | if field == 0 { 0 } else { 1 << 52 };
    let exponent = field.max(1) - 1075;
    let float_binade = i128::from(exponent) + i128::from(significand.ilog2());
    // The exact ratio lies strictly between 2^(delta-1) and 2^(delta+1).
    let delta = i128::from(numerator.bits()) - i128::from(denominator.bits());
    let magnitude = if delta < float_binade {
        Ordering::Less
    } else if delta > float_binade + 1 {
        Ordering::Greater
    } else {
        compare_products(numerator, 1, denominator, significand, exponent)
    };
    if negative {
        magnitude.reverse()
    } else {
        magnitude
    }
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

/// Return a component of the reduced exact fraction as a binary64.
pub(crate) fn rational_part(value: f64, numerator: bool) -> f64 {
    debug_assert!(value.is_finite());
    if value == 0.0 {
        return if numerator { 0.0 } else { 1.0 };
    }
    if value % 1.0 == 0.0 {
        return if numerator { value } else { 1.0 };
    }
    let (significand, exponent, sign) = num_traits::float::FloatCore::integer_decode(value);
    // A nonintegral binary64 has a power-of-two denominator. Cancel the
    // trailing zero bits before rounding the chosen component.
    let zeros = significand.trailing_zeros();
    if numerator {
        (significand >> zeros) as f64 * f64::from(sign)
    } else {
        libm::scalbn(1.0, -i32::from(exponent) - zeros as i32)
    }
}

/// Round the exact product of a rational and a finite binary64 only once.
/// A zero input corresponds to exact zero, as in the rational product.
pub(crate) fn finite_product(value: &BigRational, factor: f64) -> f64 {
    debug_assert!(factor.is_finite());
    if value.is_zero() || factor == 0.0 {
        return 0.0;
    }
    if factor.abs() == 1.0 {
        let rounded = binary64(value);
        return if factor.is_sign_negative() {
            -rounded
        } else {
            rounded
        };
    }
    const FRACTION: u64 = (1 << 52) - 1;
    const INFINITY: u64 = 0x7ff0_0000_0000_0000;
    let negative = (value.numer().sign() != value.denom().sign()) ^ factor.is_sign_negative();
    let n = value.numer().magnitude();
    let d = value.denom().magnitude();
    let raw = factor.abs().to_bits();
    let field = (raw >> 52) as i32;
    let significand = (raw & FRACTION) | if field == 0 { 0 } else { 1 << 52 };
    let exponent = field.max(1) - 1075;
    let top_bit = significand.ilog2();
    let scale =
        i128::from(n.bits()) - i128::from(d.bits()) + i128::from(top_bit) + i128::from(exponent);
    // With normalized leading words, the coefficient is between 1/2 and 4.
    let magnitude = if scale > 1024 {
        INFINITY
    } else if scale < -1077 {
        0
    } else {
        let coefficient = leading_word(n) as f64 / leading_word(d) as f64
            * (significand as f64 / (1u64 << top_bit) as f64);
        let mut bits = libm::scalbn(coefficient, scale as i32).to_bits();
        // At the boundary above each lower value, compare the complete
        // integer operands with the exact halfway point. This also covers
        // zero, subnormals, powers of two and the overflow boundary.
        let midpoint = |lower: u64| {
            let field = (lower >> 52) as i32;
            let mantissa = (lower & FRACTION) | if field == 0 { 0 } else { 1 << 52 };
            compare_products(
                n,
                significand,
                d,
                2 * mantissa + 1,
                field.max(1) - 1076 - exponent,
            )
        };
        loop {
            let odd = bits & 1 != 0;
            if bits > 0 {
                let low = midpoint(bits - 1);
                if low.is_lt() || (low.is_eq() && odd) {
                    bits -= 1;
                    continue;
                }
            }
            if bits < INFINITY {
                let high = midpoint(bits);
                if high.is_gt() || (high.is_eq() && odd) {
                    bits += 1;
                    continue;
                }
            }
            break bits;
        }
    };
    f64::from_bits(magnitude | (u64::from(negative) << 63))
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

#[cfg(test)]
mod tests {
    use super::*;
    use num_bigint::BigInt;

    #[test]
    fn mixed_order_preserves_exact_neighbors_across_binary64_exponents() {
        for field in 0..0x7ffu64 {
            for fraction in [1, (1u64 << 52) - 1] {
                for sign in [0, 1u64 << 63] {
                    let float = f64::from_bits(sign | (field << 52) | fraction);
                    let exact = BigRational::from_float(float).unwrap();
                    assert_eq!(compare_finite(&exact, float), Ordering::Equal);
                    // Perturb one low bit beyond f64 precision while retaining the sign.
                    let numerator = exact.numer() << 80usize;
                    let denominator = exact.denom() << 80usize;
                    let lower = BigRational::new_raw(&numerator - 1u8, denominator.clone());
                    let upper = BigRational::new_raw(numerator + 1u8, denominator);
                    assert_eq!(compare_finite(&lower, float), Ordering::Less);
                    assert_eq!(compare_finite(&upper, float), Ordering::Greater);
                    assert_eq!(compare_finite(&lower, -float), lower.cmp(&-exact.clone()));
                    assert_eq!(
                        compare_finite(&BigRational::ZERO, float),
                        BigRational::ZERO.cmp(&exact)
                    );
                }
            }
        }
    }

    #[test]
    fn finite_fraction_parts_match_reduced_big_rationals() {
        for field in 0..0x7ffu64 {
            for fraction in [0, 1, 2, 3 << 17, (1 << 51) + 1, (1 << 52) - 1] {
                for sign in [0, 1u64 << 63] {
                    let x = f64::from_bits(sign | (field << 52) | fraction);
                    let exact = BigRational::from_float(x).unwrap();
                    for (numerator, component) in [(true, exact.numer()), (false, exact.denom())] {
                        let expected = component.to_f64().unwrap();
                        assert_eq!(
                            super::rational_part(x, numerator).to_bits(),
                            expected.to_bits(),
                            "input {:016x}, numerator {numerator}",
                            x.to_bits()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn finite_products_match_exact_rational_rounding() {
        let two = BigInt::from(2);
        for width in [1, 52, 53, 64, 127, 1022, 1023, 1074, 2048] {
            let large = two.pow(width);
            for offset in [-1, 0, 1] {
                let integer: BigInt = &large + offset;
                let ratios = [
                    BigRational::new(integer.clone(), BigInt::from(3)),
                    BigRational::new(BigInt::from(-3), integer.clone()),
                    BigRational::new(integer, &large + 1),
                ];
                for value in ratios {
                    for exponent in [0, 1, 2, 971, 1022, 1023, 1024, 2045, 2046] {
                        for fraction in [0, 1, (1 << 51) + 3, (1 << 52) - 1] {
                            for sign in [0, 1u64 << 63] {
                                let f = f64::from_bits(sign | (exponent << 52) | fraction);
                                let oracle = BigRational::from_float(f).unwrap() * &value;
                                assert_eq!(
                                    finite_product(&value, f).to_bits(),
                                    binary64(&oracle).to_bits(),
                                    "width={width} offset={offset} factor={:016x}",
                                    f.to_bits()
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
