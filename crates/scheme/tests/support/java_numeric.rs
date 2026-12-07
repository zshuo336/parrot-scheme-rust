use num_bigint::{BigInt, BigUint};
use num_rational::BigRational;
use num_traits::{One, Zero};
use parrot_scheme_rust::{Datum, Limits, Number, Vm};

#[test]
fn rationalize_keeps_wide_interval_endpoints_private() {
    let setup = "(define big (bitwise-arithmetic-shift-left 1 65535))";
    for (call, expected) in [
        ("(rationalize big big)", "0"),
        ("(rationalize 1/3 (/ 1 big))", "1/3"),
        ("(rationalize -1/3 (/ -1 big))", "-1/3"),
        ("(rationalize 0.25 (/ 1 (- big 1)))", "0.25"),
    ] {
        assert_eq!(value(&format!("{setup} {call}")), expected, "{call}");
    }
}

#[test]
fn inexact_real_powers_use_the_parity_of_the_exact_integer_exponent() {
    assert_eq!(
        value(
            "(define odd (+ (expt 2 53) 1))
               (list (expt -1.0 (- odd 2)) (expt -1.0 (- odd 1)) (expt -1.0 odd)
                     (expt -1.0 (- odd)) (expt -1.0 (+ odd 1)) (expt -2.0 odd)
                     (expt -0.5 odd) (expt -0.5 (- odd)) (expt -0.5 (+ odd 1)))"
        ),
        "(-1.0 1.0 -1.0 -1.0 1.0 -inf.0 -0.0 -inf.0 0.0)"
    );
}

#[test]
fn unit_magnitude_powers_survive_exponents_outside_binary64() {
    assert_eq!(
        value(
            "(define huge (expt 2 1100))
               (list (expt 1.0 huge) (expt -1.0 huge) (expt -1.0 (+ huge 1))
                     (expt -1.0 (- -1 huge)) (expt 1.0 (- huge)) (expt -2.0 (- -1 huge)))"
        ),
        "(1.0 1.0 -1.0 -1.0 1.0 -0.0)"
    );
}

#[test]
fn exact_division_limits_only_requested_results() {
    let inputs = "(define n (bitwise-arithmetic-shift-left 1 33000)) (define s (/ 1 n)) (define t (/ 1 (+ n 1))) ";
    let check =
        |body: &str, expected: &str| assert_eq!(value(&format!("{inputs}{body}")), expected);
    check(
        "(list (mod n s) (mod0 (- n) (- s)) (div s t) (div0 (- s) t))",
        "(0 0 1 -1)",
    );
    for mode in ["div-and-mod", "div0-and-mod0"] {
        check(
            &format!(
                "(call-with-values (lambda () ({mode} s (+ n 1))) (lambda (q r) (and (= q 0) (= r s))))"
            ),
            "#t",
        );
    }
    for call in [
        "(div n s)",
        "(div0 n s)",
        "(mod s t)",
        "(mod0 s t)",
        "(div-and-mod n s)",
        "(div0-and-mod0 s t)",
    ] {
        check(
            &format!(
                "(guard (c ((implementation-restriction-violation? c) 'limited)) (call-with-values (lambda () {call}) list))"
            ),
            "limited",
        );
    }
}
fn evaluate(source: &str) -> Number {
    let mut vm = Vm::default();
    let result = vm
        .eval_named(
            "exact-transcendentals.ss",
            &format!("(import (rnrs)) {source}"),
        )
        .unwrap();
    match vm.export_value(&result.objects[0]).unwrap() {
        Datum::Number(number) => number,
        _ => panic!("not a number"),
    }
}
fn value(source: &str) -> String {
    Vm::default()
        .eval(&format!("(import (rnrs)) {source}"))
        .unwrap()
        .values
        .join(" ")
}
fn close(expected: f64, actual: f64) {
    let ulp = if expected == 0.0 || expected.abs() < f64::MIN_POSITIVE {
        f64::from_bits(1)
    } else if expected.abs() == f64::MAX {
        f64::MAX - f64::from_bits(f64::MAX.to_bits() - 1)
    } else {
        f64::from_bits(expected.abs().to_bits() + 1) - expected.abs()
    };
    assert!(
        (actual - expected).abs() <= ulp * 2.0,
        "expected={expected:?}, actual={actual:?}, tolerance={:?}",
        ulp * 2.0
    );
}
struct JavaRandom(u64);
impl JavaRandom {
    fn new(seed: u64) -> Self {
        Self((seed ^ 0x5deece66d) & ((1 << 48) - 1))
    }
    fn next(&mut self, bits: u32) -> u32 {
        self.0 = self.0.wrapping_mul(0x5deece66d).wrapping_add(11) & ((1 << 48) - 1);
        (self.0 >> (48 - bits)) as u32
    }
    fn long(&mut self) -> u64 {
        let high = self.next(32) as i32 as i64;
        let low = self.next(32) as i32 as i64;
        (high << 32).wrapping_add(low) as u64
    }
    fn bounded(&mut self, bound: u32) -> i64 {
        loop {
            let bits = self.next(31);
            let value = bits % bound;
            if bits.wrapping_sub(value).wrapping_add(bound - 1) as i32 >= 0 {
                return value as i64;
            }
        }
    }
}
#[test]
fn exact_binary_roundtrips_original_java_random_sequence() {
    let mut random = JavaRandom::new(0x666c6f6e756d);
    for _ in 0..10000 {
        let original = f64::from_bits(random.long());
        if original.is_finite() && original != 0.0 {
            let exact = Number::Exact(BigRational::from_float(original).unwrap());
            assert_eq!(exact.as_f64().to_bits(), original.to_bits(), "{original:?}");
        }
    }
}
#[test]
fn rational_halfway_subnormal_and_overflow_conversions() {
    let two53 = BigInt::one() << 53;
    let scale = BigInt::one() << 400;
    let mid = BigRational::new(&two53 + 1, &two53 + BigInt::zero());
    let above = BigRational::new((&two53 + 1) * &scale + 1, &two53 * &scale);
    let below = BigRational::new((&two53 + 1) * &scale - 1, &two53 * &scale);
    for (expected, exact) in [
        (1.0, mid),
        (f64::from_bits(1.0f64.to_bits() + 1), above),
        (1.0, below),
        (0.0, BigRational::new(BigInt::one(), BigInt::one() << 1075)),
        (
            f64::from_bits(1),
            BigRational::new(3.into(), BigInt::one() << 1076),
        ),
        (-0.0, BigRational::new((-1).into(), BigInt::one() << 1076)),
        (
            f64::INFINITY,
            BigRational::from_integer(BigInt::one() << 1024),
        ),
    ] {
        assert_eq!(Number::Exact(exact).as_f64().to_bits(), expected.to_bits());
    }
}
#[test]
fn fixnum_random_arithmetic_matches_exact_integer_oracle() {
    let mut random = JavaRandom::new(0x706172726f74);
    let mut checks = String::from("(and ");
    for _ in 0..100 {
        let a = random.bounded(1_000_000) - 500_000;
        let b = random.bounded(1_000_000) - 500_000;
        checks.push_str(&format!(
            "(= (fx+ {a} {b}) {}) (= (fx* {a} {b}) {}) ",
            a + b,
            BigInt::from(a) * BigInt::from(b)
        ));
    }
    checks.push(')');
    assert_eq!(value(&checks), "#t");
}
fn integer_sqrt(number: BigUint) -> BigUint {
    if number.is_zero() {
        return number;
    }
    let mut guess = BigUint::one() << number.bits().div_ceil(2);
    loop {
        let next = (&guess + &number / &guess) >> 1;
        if next >= guess {
            return guess;
        }
        guess = next;
    }
}
#[test]
fn scaled_rational_roots_match_independent_integer_oracle() {
    for exponent in [
        -2200i32, -2149, -2148, -2047, -1075, -1, 0, 1, 1023, 2045, 2046, 2047, 2200,
    ] {
        let mut numerator = BigUint::from(7u8);
        let mut denominator = BigUint::from(3u8);
        if exponent < 0 {
            denominator <<= exponent.unsigned_abs();
        } else {
            numerator <<= exponent as u32;
        }
        let root = integer_sqrt((&numerator << 4608usize) / &denominator);
        let expected = Number::Exact(BigRational::new(root.into(), BigInt::one() << 2304)).as_f64();
        let actual = evaluate(&format!("(sqrt {numerator}/{denominator})")).as_f64();
        if expected.is_infinite() {
            assert_eq!(actual, expected);
        } else {
            close(expected, actual);
        }
    }
}
#[test]
fn negative_exact_roots_keep_principal_imaginary_part() {
    for (input, scale) in [
        ("(* -2 (expt 10 400))", 1e200),
        ("(/ -2 (expt 10 400))", 1e-200),
    ] {
        let Number::Complex(parts) = evaluate(&format!("(sqrt {input})")) else {
            panic!("expected complex root")
        };
        assert_eq!(parts.0.as_f64(), 0.0);
        assert!(parts.1.as_f64() > 0.0);
        close(2.0f64.sqrt() * scale, parts.1.as_f64());
    }
}
#[test]
fn min_checks_every_invalid_argument_even_after_nan() {
    minmax("min");
}
#[test]
fn max_checks_every_invalid_argument_even_after_nan() {
    minmax("max");
}
fn rejects(source: &str) {
    assert_eq!(
        value(&format!(
            "(guard (c ((assertion-violation? c) #t) (else #f)) {source} #f)"
        )),
        "#t",
        "{source}"
    );
}
fn minmax(name: &str) {
    for bad in ["#f", "'bad", "'()", "1+i", "1.0+0.0i"] {
        rejects(&format!("({name} +nan.0 {bad})"));
        rejects(&format!("({name} 1 +nan.0 2 {bad})"));
        rejects(&format!("({name} {bad} +nan.0)"));
    }
}
#[test]
fn minmax_and_flonum_arity_and_full_checks() {
    for source in [
        "(min)",
        "(max)",
        "(flmin +nan.0 #f)",
        "(flmax 1.0 +nan.0 #f)",
    ] {
        rejects(source);
    }
}
#[test]
fn small_logarithmic_rotations_keep_both_components() {
    let root = core::f64::consts::SQRT_2;
    let log = core::f64::consts::LN_2;
    let projection = root * log * 1e-20;
    for (source, real, imaginary) in [
        (
            "(expt -2 (make-rectangular 1/2 (expt 10 -20)))",
            -projection,
            root,
        ),
        (
            "(expt -2 (make-rectangular 1/2 (- (expt 10 -20))))",
            projection,
            root,
        ),
        (
            "(expt -2.0-0.0i (make-rectangular 1/2 (expt 10 -20)))",
            projection,
            -root,
        ),
        (
            "(expt 0-2i (make-rectangular 1 (expt 10 -20)))",
            2.0 * log * 1e-20,
            -2.0,
        ),
    ] {
        let Number::Complex(parts) = evaluate(source) else {
            panic!("expected two components for {source}")
        };
        for (expected, actual) in [(real, parts.0.as_f64()), (imaginary, parts.1.as_f64())] {
            assert!(
                (actual / expected - 1.0).abs() <= 4e-13,
                "{source}: {actual} vs {expected}"
            );
        }
    }
}

#[test]
fn exact_complex_atan_preserves_distances_to_both_poles() {
    use core::f64::consts::{FRAC_PI_4, FRAC_PI_8, LN_2};
    for side in [-1, 1] {
        for y in [-1, 1] {
            let source = format!("(atan (make-rectangular (/ {side} (expt 2 1200)) {y}))");
            let Number::Complex(parts) = evaluate(&source) else {
                panic!("expected complex atan for {source}")
            };
            close(f64::from(side) * FRAC_PI_4, parts.0.as_f64());
            close(f64::from(y) * 600.5 * LN_2, parts.1.as_f64());
        }
        let source = format!(
            "(let ((u (/ 1 (expt 2 1200)))) (atan (make-rectangular u (+ 1 (* {side} u)))))"
        );
        let Number::Complex(parts) = evaluate(&source) else {
            panic!("expected complex atan for {source}")
        };
        close(
            if side < 0 { FRAC_PI_8 } else { 3.0 * FRAC_PI_8 },
            parts.0.as_f64(),
        );
        close(600.25 * LN_2, parts.1.as_f64());
    }
}

#[test]
fn exact_complex_atan_uses_the_principal_branch_on_the_imaginary_axis() {
    for sign in [-1, 1] {
        let source = format!("(atan (make-rectangular 0 {}))", 2 * sign);
        let Number::Complex(parts) = evaluate(&source) else {
            panic!("expected complex atan for {source}")
        };
        close(
            f64::from(sign) * core::f64::consts::FRAC_PI_2,
            parts.0.as_f64(),
        );
        close(f64::from(sign) * 3.0_f64.ln() / 2.0, parts.1.as_f64());
    }
}

#[test]
fn underflowed_logarithmic_rotation_survives_an_overflowed_radius() {
    let source = "(let ((n (expt 10 400))) (expt (- (* n n)) (make-rectangular 1/2 (/ 1 n))))";
    let Number::Complex(parts) = evaluate(source) else {
        panic!("expected two components")
    };
    let real = parts.0.as_f64();
    assert!(
        (real / (-800.0 * core::f64::consts::LN_10) - 1.0).abs() <= 4e-13,
        "{real}"
    );
    assert_eq!(parts.1.as_f64(), f64::INFINITY);
}

#[test]
fn exact_offsets_survive_large_phase_reduction() {
    for sign in [-1, 1] {
        let Number::Complex(parts) =
            evaluate(&format!("(expt -1 (+ 1 (/ {} (expt 10 200))))", -sign))
        else {
            panic!("not complex")
        };
        close(-1.0, parts.0.as_f64());
        close(
            sign as f64 * core::f64::consts::PI * 1e-200,
            parts.1.as_f64(),
        );
    }
}
#[cfg(feature = "std")]
#[test]
fn numeric_failures_keep_named_source_lines_and_engine_reuse() {
    use parrot_scheme_rust::{Engine, ErrorKind};
    let mut engine = Engine::default();
    for (name, expression, kind) in [
        ("bad-expt.ss", "(expt 'bad 1/4)", ErrorKind::Assertion),
        ("bad-expt.ss", "(expt 2 'bad)", ErrorKind::Assertion),
        ("unhandled-expt.ss", "(expt 0 #f)", ErrorKind::Assertion),
        ("unhandled-expt.ss", "(expt #f 0)", ErrorKind::Assertion),
        ("unhandled-expt.ss", "(expt 0 -1)", ErrorKind::Unsupported),
        ("unhandled-log.ss", "(log 0)", ErrorKind::Assertion),
        ("unhandled-log.ss", "(log 0 1+i)", ErrorKind::Assertion),
        ("unhandled-log.ss", "(log 1+i 0)", ErrorKind::Assertion),
    ] {
        let error = engine
            .evaluate_named(name, &format!("(import (rnrs))\n{expression}"))
            .unwrap_err();
        assert_eq!(error.kind, kind);
        let span = error.span.unwrap();
        assert_eq!(span.name, name);
        assert_eq!(span.line, 2);
        assert!(span.source.is_some());
        assert_eq!(
            engine
                .evaluate_named("reuse.ss", "(import (rnrs)) (+ 40 2)")
                .unwrap()
                .values,
            ["42"]
        );
    }
}
#[test]
fn budgeted_numeric_callbacks_cannot_loop_unboundedly() {
    let mut vm = Vm::new(Limits {
        instructions: 500,
        ..Default::default()
    })
    .unwrap();
    assert!(vm.eval("(let loop () (loop))").is_err());
}
#[test]
fn logarithm_zero_checks_all_original_representations_and_both_operands() {
    for zero in [
        "0",
        "0/7",
        "#x0",
        "#e0.0",
        "0+0i",
        "#e0.0+0.0i",
        "(make-rectangular 0 0)",
        "(exact -0.0)",
    ] {
        rejects(&format!("(log {zero})"));
    }
    for other in ["2", "-2", "2.0", "-2.0", "1+i", "1.0-1.0i", "0.0", "0"] {
        rejects(&format!("(log 0 {other})"));
        rejects(&format!("(log {other} 0)"));
    }
}
fn close_complex(real: f64, imaginary: f64, actual: Number) {
    let (re, im) = match actual {
        Number::Complex(parts) => (parts.0.as_f64(), parts.1.as_f64()),
        other => (other.as_f64(), 0.0),
    };
    fn part(expected: f64, actual: f64) {
        let ulp = if expected == 0.0 || expected.abs() < f64::MIN_POSITIVE {
            f64::from_bits(1)
        } else {
            f64::from_bits(expected.abs().to_bits() + 1) - expected.abs()
        };
        assert!(
            (actual - expected).abs() <= ulp * 8.0,
            "expected={expected:?},actual={actual:?}"
        );
    }
    part(real, re);
    part(imaginary, im);
}
#[test]
fn negative_log_bases_preserve_sign_across_original_extremes() {
    let pi = core::f64::consts::PI;
    for power in [-500, -400, -324, -323, -2, 0, 2, 400, 500] {
        for numerator in ["1", "2", "1/2", "1.0", "2.0", "0.5"] {
            let logarithm = if numerator == "1/2" || numerator == "0.5" {
                -2.0f64.ln()
            } else if numerator.starts_with('2') {
                2.0f64.ln()
            } else {
                0.0
            };
            let base = power as f64 * 10.0f64.ln();
            let denominator = base * base + pi * pi;
            close_complex(
                logarithm * base / denominator,
                -logarithm * pi / denominator,
                evaluate(&format!("(log {numerator} (- (expt 10 {power})))")),
            );
        }
    }
}
#[test]
fn rational_and_negative_numerators_keep_principal_logs() {
    let pi = core::f64::consts::PI;
    let base = (3.0f64 / 7.0).ln() - 400.0 * 10.0f64.ln();
    let denominator = base * base + pi * pi;
    for power in [-400, 400] {
        let numerator = power as f64 * 10.0f64.ln();
        close_complex(
            numerator * base / denominator,
            -numerator * pi / denominator,
            evaluate(&format!(
                "(log (expt 10 {power}) (/ -3 (* 7 (expt 10 400))))"
            )),
        );
    }
    let base = -400.0 * 10.0f64.ln();
    let denominator = base * base + pi * pi;
    for power in [-400, 0, 400] {
        let numerator = power as f64 * 10.0f64.ln();
        close_complex(
            (numerator * base + pi * pi) / denominator,
            pi * (base - numerator) / denominator,
            evaluate(&format!("(log (- (expt 10 {power})) (/ -1 (expt 10 400)))")),
        );
    }
}
#[test]
fn explicit_complex_log_base_signed_zero_keeps_branch_direction() {
    let real = 2.0f64.ln();
    let pi = core::f64::consts::PI;
    let denominator = real * real + pi * pi;
    close_complex(
        real * real / denominator,
        -real * pi / denominator,
        evaluate("(log 2 -2.0+0.0i)"),
    );
    close_complex(
        real * real / denominator,
        real * pi / denominator,
        evaluate("(log 2 -2.0-0.0i)"),
    );
}
