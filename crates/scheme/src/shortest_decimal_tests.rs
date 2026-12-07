use crate::{Number, Vm};
use alloc::{format, string::ToString};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

// Oracle从原始binary64位和十进制整数构造分数，不调用格式化器的舍入辅助函数。
fn power(base: u32, exponent: i32) -> BigRational {
    let n = BigInt::from(base).pow(exponent.unsigned_abs());
    if exponent < 0 {
        BigRational::new(BigInt::one(), n)
    } else {
        BigRational::from_integer(n)
    }
}
fn exact(number: f64) -> BigRational {
    let bits = number.abs().to_bits();
    let exponent = ((bits >> 52) & 2047) as i32;
    let fraction = bits & ((1u64 << 52) - 1);
    let mantissa = fraction | if exponent == 0 { 0 } else { 1u64 << 52 };
    BigRational::from_integer(mantissa.into())
        * power(
            2,
            if exponent == 0 {
                -1074
            } else {
                exponent - 1075
            },
        )
}
fn decimal(text: &str) -> (BigRational, usize) {
    let body = text.split('|').next().unwrap().trim_start_matches('-');
    let (digits, exponent) = body
        .split_once('E')
        .map(|(a, b)| (a, b.parse::<i32>().unwrap()))
        .unwrap_or((body, 0));
    let fractional = digits.split_once('.').map_or(0, |(_, part)| part.len());
    let digits = digits.replace('.', "");
    let precision = digits
        .trim_start_matches('0')
        .trim_end_matches('0')
        .len()
        .max(1);
    let numerator = digits.parse::<BigInt>().unwrap();
    (
        BigRational::from_integer(numerator) * power(10, exponent - fractional as i32),
        precision,
    )
}
fn shorter(value: &BigRational, precision: usize) -> [BigRational; 2] {
    let mut exponent =
        value.numer().to_string().len() as i32 - value.denom().to_string().len() as i32;
    while value < &power(10, exponent) {
        exponent -= 1;
    }
    while value >= &power(10, exponent + 1) {
        exponent += 1;
    }
    let quantum = power(10, exponent - precision as i32 + 1);
    let scaled = value / &quantum;
    let down = scaled.to_integer();
    let up = if scaled.is_integer() {
        down.clone()
    } else {
        &down + 1
    };
    [
        BigRational::from_integer(down) * &quantum,
        BigRational::from_integer(up) * quantum,
    ]
}
fn inside(
    value: &BigRational,
    lower: &BigRational,
    upper: &BigRational,
    low_inclusive: bool,
    high_inclusive: bool,
) -> bool {
    (value > lower || low_inclusive && value == lower)
        && (value < upper || high_inclusive && value == upper)
}
fn round_even(value: &BigRational) -> BigInt {
    let mut integer = value.to_integer();
    let remainder = value.numer() % value.denom();
    let doubled = remainder * 2;
    if doubled > *value.denom() || doubled == *value.denom() && integer.bit(0) {
        integer += 1;
    }
    integer
}
fn subnormal_matches(decimal: &BigRational, number: f64, width: u32) -> bool {
    let units = decimal.abs() * power(2, 1074);
    if units.is_zero() {
        return false;
    }
    let mut exponent = units.numer().bits() as i32 - units.denom().bits() as i32;
    while units < power(2, exponent) {
        exponent -= 1;
    }
    while units >= power(2, exponent + 1) {
        exponent += 1;
    }
    let quantum = power(2, exponent - width as i32 + 1);
    let rounded = BigRational::from_integer(round_even(&(&units / &quantum))) * quantum;
    round_even(&rounded) == BigInt::from(number.to_bits() & ((1u64 << 52) - 1))
}
fn verify_subnormal(number: f64, output: &BigRational, precision: usize, width: u32) {
    assert!(
        subnormal_matches(output, number, width),
        "{number:?} {output}|{width}"
    );
    if precision > 1 {
        for candidate in shorter(&exact(number), precision - 1) {
            assert!(
                !subnormal_matches(&candidate, number, width),
                "shorter {candidate} exists for {number:?} {output}|{width}"
            );
        }
    }
}
fn parsed(text: &str) -> f64 {
    let Some(Number::Inexact(value)) = Number::parse(text, 65536).unwrap() else {
        panic!("not an inexact real: {text}")
    };
    value
}
fn verify(number: f64) {
    let text = crate::decimal::format_real(number, None);
    assert!(text.contains('.'), "{text}");
    assert_eq!(parsed(&text).to_bits(), number.to_bits(), "{text}");
    let (output, precision) = decimal(&text);
    if let Some((_, width)) = text.split_once('|') {
        assert!(number.abs() < f64::MIN_POSITIVE && number != 0.0);
        let width = width.parse::<u32>().unwrap();
        let fraction = number.to_bits() & ((1u64 << 52) - 1);
        assert_eq!(width, 64 - fraction.leading_zeros());
        verify_subnormal(number, &output, precision, width);
    } else if precision > 1 {
        let positive = number.abs();
        let value = exact(positive);
        let previous = exact(f64::from_bits(positive.to_bits() - 1));
        let following = if positive == f64::MAX {
            &value + (&value - &previous)
        } else {
            exact(f64::from_bits(positive.to_bits() + 1))
        };
        let lower = (&value + previous) / BigInt::from(2);
        let upper = (&value + following) / BigInt::from(2);
        let even = number.to_bits() & 1 == 0;
        for candidate in shorter(&value, precision - 1) {
            assert!(
                !inside(&candidate, &lower, &upper, even, even),
                "shorter {candidate} exists for {text}"
            );
        }
    }
}
struct SplitRandom(u64);
impl SplitRandom {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    fn subnormal(&mut self) -> u64 {
        let range = (1u64 << 52) - 1;
        loop {
            let sample = self.next() >> 1;
            let remainder = sample % range;
            if sample + range - 1 - remainder <= i64::MAX as u64 {
                return remainder + 1;
            }
        }
    }
}

#[test]
fn default_decimal_representations_cover_finite_and_nonfinite_boundaries() {
    for (number, text) in [
        (1e23, "1.0E23"),
        (f64::from_bits(1), "5.0E-324|1"),
        (f64::from_bits(2), "1.0E-323|2"),
        (f64::MAX, "1.7976931348623157E308"),
        (f64::MIN_POSITIVE, "2.2250738585072014E-308"),
        (-f64::from_bits(1), "-5.0E-324|1"),
        (0.0, "0.0"),
        (-0.0, "-0.0"),
        (f64::INFINITY, "+inf.0"),
        (f64::NEG_INFINITY, "-inf.0"),
        (f64::NAN, "+nan.0"),
    ] {
        assert_eq!(crate::decimal::format_real(number, None), text);
    }
}
#[test]
fn seeded_binary64_round_trips_across_radices_and_explicit_widths() {
    let mut random = SplitRandom(0x726e7273);
    for _ in 0..256 {
        let value = f64::from_bits(random.next());
        if !value.is_finite() {
            continue;
        }
        let number = Number::Inexact(value);
        for radix in [2, 8, 10, 16] {
            let text = number.write_radix(radix).unwrap();
            let parsed = Number::parse_radix(&text, 1_000_000, radix)
                .unwrap()
                .unwrap();
            assert!(matches!(parsed, Number::Inexact(_)), "{text}");
            assert_eq!(
                parsed.as_f64().to_bits(),
                value.to_bits(),
                "radix {radix}: {text}"
            );
        }
        for width in [1, 2, 52, 53, 54] {
            let text = number.write_precision(width);
            let parsed = Number::parse(&text, 1_000_000).unwrap().unwrap();
            assert_eq!(
                parsed.as_f64().to_bits(),
                value.to_bits(),
                "width {width}: {text}"
            );
        }
    }
}
#[test]
fn default_subnormal_widths_describe_the_actual_grid() {
    for bit in 0..52 {
        for fraction in [1u64 << bit, (1u64 << bit) + 1, (1u64 << (bit + 1)) - 1] {
            for sign in [0, 1u64 << 63] {
                let number = f64::from_bits(fraction | sign);
                let text = crate::decimal::format_real(number, None);
                assert!(
                    text.ends_with(&format!("|{}", 64 - fraction.leading_zeros())),
                    "{text}"
                );
                verify(number);
            }
        }
    }
    for number in [
        0.0,
        -0.0,
        f64::MIN_POSITIVE,
        -f64::MIN_POSITIVE,
        1.0,
        f64::MAX,
        f64::INFINITY,
        f64::NAN,
    ] {
        assert!(!crate::decimal::format_real(number, None).contains('|'));
    }
    assert_eq!(
        crate::decimal::format_real(f64::from_bits(1), Some(53)),
        "5.0E-324|53"
    );
    assert_eq!(
        crate::decimal::format_real(f64::from_bits(2), Some(1)),
        "1.0E-323|1"
    );
}
#[test]
fn seeded_subnormal_samples_match_independent_double_rounding() {
    let mut random = SplitRandom(0x7375626e6f726d);
    for _ in 0..512 {
        let number = f64::from_bits(random.subnormal());
        verify(number);
        verify(-number);
        for width in [1, 2, 3, 51, 52] {
            let text = crate::decimal::format_real(number, Some(width));
            let actual_width = text.split_once('|').unwrap().1.parse().unwrap();
            let (output, precision) = decimal(&text);
            verify_subnormal(number, &output, precision, actual_width);
        }
    }
}
#[test]
fn every_scheme_printer_preserves_subnormal_widths_and_signed_components() {
    let source = "(import (rnrs)) (for-all (lambda (n expected) (let* ((text (number->string n)) (outputs (map (lambda (printer) (call-with-string-output-port (lambda (p) (printer n p)))) (list write display (lambda (n p) (put-datum p n)))))) (and (string=? text expected) (eqv? n (string->number text)) (for-all (lambda (s) (string=? text s)) outputs)))) '(5e-324 -5e-324 1e-323 1e-323-5e-324i 5e-324+inf.0i) '(\"5.0E-324|1\" \"-5.0E-324|1\" \"1.0E-323|2\" \"1.0E-323|2-5.0E-324|1i\" \"5.0E-324|1+inf.0i\"))";
    assert_eq!(Vm::default().eval(source).unwrap().values, ["#t"]);
}
#[test]
fn explicit_widths_use_the_fewest_decimal_digits() {
    for (number, width, text) in [
        (128.0, 1, "100.0|1"),
        (64.0, 1, "60.0|1"),
        (16.0, 1, "20.0|1"),
        (128.0, 53, "128.0|53"),
        (-128.0, 1, "-100.0|1"),
    ] {
        assert_eq!(crate::decimal::format_real(number, Some(width)), text);
    }
}
#[test]
fn every_binary_exponent_neighbour_and_seeded_binary64_has_no_shorter_decimal() {
    for exponent in -1074..=1023 {
        let number = libm::scalbn(1.0, exponent);
        verify(number);
        if number > f64::from_bits(1) {
            verify(f64::from_bits(number.to_bits() - 1));
        }
        if number < f64::MAX {
            verify(f64::from_bits(number.to_bits() + 1));
        }
    }
    let mut random = SplitRandom(0x73686f7274657374);
    for _ in 0..2048 {
        let number = f64::from_bits(random.next());
        if number.is_finite() && number != 0.0 {
            verify(number);
        }
    }
}
#[test]
fn every_explicit_width_exponent_matches_the_independent_rounding_interval() {
    for exponent in -1074..=1023 {
        let number = libm::scalbn(1.0, exponent);
        for width in [1, 2, 3, 52, 53, 54] {
            let text = crate::decimal::format_real(number, Some(width));
            assert_eq!(parsed(&text).to_bits(), number.to_bits(), "{text}");
            if width >= 53 || exponent < -1022 {
                continue;
            }
            let value = exact(number);
            let quantum = power(2, exponent - width as i32 + 1);
            let lower = &value - &quantum / BigInt::from(4);
            let upper = &value + &quantum / BigInt::from(2);
            let (output, precision) = decimal(&text);
            assert!(inside(&output, &lower, &upper, true, width > 1), "{text}");
            if precision > 1 {
                for candidate in shorter(&value, precision - 1) {
                    assert!(
                        !inside(&candidate, &lower, &upper, true, width > 1),
                        "shorter {candidate} exists for {text}"
                    );
                }
            }
        }
    }
}
