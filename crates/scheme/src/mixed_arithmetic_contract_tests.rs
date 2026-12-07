use crate::Number;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::One;

fn calculate(a: &Number, b: &Number, op: char) -> f64 {
    let result = a.calculate(b, op, 65536).unwrap();
    let Number::Inexact(value) = result else {
        panic!("mixed result must be inexact: {result:?}")
    };
    value
}
fn same(expected: f64, actual: f64) {
    if expected.is_nan() {
        assert!(actual.is_nan());
    } else {
        assert_eq!(
            expected.to_bits(),
            actual.to_bits(),
            "expected {expected:?}, actual {actual:?}"
        );
    }
}
fn rational(n: BigInt, d: BigInt) -> Number {
    Number::Exact(BigRational::new(n, d))
}

#[test]
fn finite_complex_products_round_after_combining_range_limited_terms() {
    let fixture = include_str!("../tests/fixtures/complex-product-binary64.tsv");
    let mut count = 0;
    for row in fixture.lines().filter(|row| !row.starts_with('#')) {
        let values: alloc::vec::Vec<_> = row
            .split_whitespace()
            .map(|word| f64::from_bits(u64::from_str_radix(word, 16).unwrap()))
            .collect();
        let [a, b, c, d, real, imag] = values[..] else {
            panic!("invalid oracle row")
        };
        let z = Number::rectangular(Number::Inexact(a), Number::Inexact(b)).unwrap();
        let w = Number::rectangular(Number::Inexact(c), Number::Inexact(d)).unwrap();
        for left in [&z, &z.converted(true).unwrap()] {
            for (x, y) in [(left, &w), (&w, left)] {
                let result = x.calculate(y, '*', 65536).unwrap();
                assert!(matches!(result, Number::Complex(_)));
                let (re, im) = result.parts();
                same(real, re.as_f64());
                same(imag, im.as_f64());
                count += 1;
            }
        }
    }
    assert_eq!(count, 120);
}

#[test]
fn infinite_complex_products_recover_determinate_components() {
    let inf = f64::INFINITY;
    let nan = f64::NAN;
    for (a, b, c, d, real, imag) in [
        (inf, inf, 1.0, 0.0, inf, inf),
        (inf, nan, 2.0, 3.0, inf, inf),
        (inf, -inf, 0.0, -1.0, -inf, -inf),
        (0.0, 0.0, inf, -inf, nan, nan),
    ] {
        let z = Number::rectangular(Number::Inexact(a), Number::Inexact(b)).unwrap();
        let w = Number::rectangular(Number::Inexact(c), Number::Inexact(d)).unwrap();
        for (x, y) in [(&z, &w), (&w, &z)] {
            let (re, im) = x.calculate(y, '*', 65536).unwrap().into_parts();
            same(real, re.as_f64());
            same(imag, im.as_f64());
        }
    }
}

#[test]
fn finite_scaling_and_halfway_results_round_only_after_the_whole_operation() {
    same(
        1.0,
        calculate(
            &rational((BigInt::one() << 54) + 1, BigInt::one() << 54),
            &Number::Inexact(-0.0),
            '+',
        ),
    );
    let half = rational(BigInt::one(), BigInt::one() << 53);
    same(1.0, calculate(&Number::Inexact(1.0), &half, '+'));
    same(
        f64::from_bits(1.0_f64.to_bits() + 2),
        calculate(
            &Number::Inexact(f64::from_bits(1.0_f64.to_bits() + 1)),
            &half,
            '+',
        ),
    );
    let over = rational((BigInt::from(3) << 54) + 1, BigInt::one() << 1129);
    same(
        f64::from_bits(2),
        calculate(&over, &Number::Inexact(1.0), '*'),
    );
}

#[test]
fn mixed_zeros_preserve_ieee_signs_without_exact_overflow_nan() {
    let huge = BigInt::from(10).pow(400);
    for exact in [
        rational(huge.clone(), BigInt::one()),
        rational(BigInt::one(), huge),
    ] {
        for sign in [-1, 1] {
            let Number::Exact(mut x) = exact.clone() else {
                unreachable!()
            };
            if sign < 0 {
                x = -x;
            }
            let x = Number::Exact(x);
            for zero in [0.0, -0.0] {
                same(
                    sign as f64 * zero,
                    calculate(&x, &Number::Inexact(zero), '*'),
                );
                same(
                    zero / sign as f64,
                    calculate(&Number::Inexact(zero), &x, '/'),
                );
                same(
                    sign as f64 / zero,
                    calculate(&x, &Number::Inexact(zero), '/'),
                );
            }
            same(
                sign as f64 / f64::INFINITY,
                calculate(&x, &Number::Inexact(f64::INFINITY), '/'),
            );
        }
    }
    same(
        -0.0,
        calculate(&Number::Inexact(-0.0), &Number::integer(0), '-'),
    );
    same(
        0.0,
        calculate(&Number::integer(0), &Number::Inexact(-0.0), '-'),
    );
}

#[test]
fn two_flonums_keep_all_original_ieee_combinations() {
    let values = [
        0.0,
        -0.0,
        f64::from_bits(1),
        -f64::MIN_POSITIVE,
        0.1,
        -3.0,
        f64::MAX,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ];
    for a in values {
        for b in values {
            for op in ['+', '-', '*', '/'] {
                let expected = match op {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    '/' => a / b,
                    _ => unreachable!(),
                };
                same(
                    expected,
                    calculate(&Number::Inexact(a), &Number::Inexact(b), op),
                );
            }
        }
    }
}

#[test]
fn all_180_seeded_samples_match_independent_1800_digit_decimal_oracle() {
    let fixture = include_str!("../tests/fixtures/mixed-arithmetic-oracle.tsv");
    let mut samples = 0;
    for row in fixture.lines().filter(|row| !row.starts_with('#')) {
        let columns: alloc::vec::Vec<_> = row.split('\t').collect();
        assert_eq!(columns.len(), 11);
        let a = rational(columns[0].parse().unwrap(), columns[1].parse().unwrap());
        let b = Number::Inexact(f64::from_bits(u64::from_str_radix(columns[2], 16).unwrap()));
        for (index, op) in ['+', '-', '*', '/'].into_iter().enumerate() {
            same(
                f64::from_bits(u64::from_str_radix(columns[3 + index * 2], 16).unwrap()),
                calculate(&a, &b, op),
            );
            same(
                f64::from_bits(u64::from_str_radix(columns[4 + index * 2], 16).unwrap()),
                calculate(&b, &a, op),
            );
        }
        samples += 1;
    }
    assert_eq!(samples, 180);
}

#[test]
fn complex_quotients_retain_small_components_across_scales() {
    let fixture = include_str!("../tests/fixtures/complex-quotient-binary64.tsv");
    let mut count = 0;
    for row in fixture.lines().filter(|row| !row.starts_with('#')) {
        let values: alloc::vec::Vec<_> = row
            .split_whitespace()
            .map(|word| f64::from_bits(u64::from_str_radix(word, 16).unwrap()))
            .collect();
        let [a, b, c, d, re, im] = values[..] else {
            panic!("invalid quotient fixture")
        };
        let numerator = Number::rectangular(Number::Inexact(a), Number::Inexact(b)).unwrap();
        let divisor = Number::rectangular(Number::Inexact(c), Number::Inexact(d)).unwrap();
        let exact_numerator = numerator.converted(true).unwrap();
        let exact_divisor = divisor.converted(true).unwrap();
        for (x, y) in [
            (&numerator, &divisor),
            (&exact_numerator, &divisor),
            (&numerator, &exact_divisor),
        ] {
            let (real, imaginary) = x.calculate(y, '/', 65536).unwrap().into_parts();
            same(re, real.as_f64());
            same(im, imaginary.as_f64());
            count += 1;
        }
    }
    assert_eq!(count, 36);
}
