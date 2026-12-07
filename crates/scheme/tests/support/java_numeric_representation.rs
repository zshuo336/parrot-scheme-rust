use parrot_scheme_rust::{Datum, ErrorKind, Limits, Number, Vm, read};

fn value(body: &str, expected: &str) {
    let result = Vm::default()
        .eval_named(
            "numeric-representation.ss",
            &format!("(import (rnrs)) {body}"),
        )
        .unwrap();
    assert_eq!(result.values, [expected], "{body}");
}

fn close_to(program: &str, expected: f64) {
    let result = Vm::default().eval_named("exact-angle.ss", program).unwrap();
    assert_eq!(result.values.len(), 1, "{program}");
    let actual = match result.values[0].as_str() {
        "+inf.0" => f64::INFINITY,
        "-inf.0" => f64::NEG_INFINITY,
        text => text.parse::<f64>().unwrap(),
    };
    if expected.is_infinite() {
        assert_eq!(actual, expected, "{program}");
    } else {
        assert_eq!(
            actual.is_sign_negative(),
            expected.is_sign_negative(),
            "{program}"
        );
        assert!(
            actual.to_bits().abs_diff(expected.to_bits()) <= 3,
            "{program}: {actual} != {expected}"
        );
    }
}

#[test]
fn trigonometry_reduces_exact_angles_before_binary64_rounding() {
    for (program, expected) in [
        ("(sin (+ (expt 2 53) 1))", -0.9034039880133538),
        ("(cos (- (+ (expt 2 53) 1)))", 0.4287904318447045),
        ("(tan (+ (expt 2 53) 1))", -2.106866014073142),
        ("(sin (expt 2 1024))", -0.9307036206040147),
        ("(tan (/ (+ (expt 2 65534) 1) 7))", -3.2845715795684645),
        ("(real-part 1@9007199254740993)", 0.4287904318447045),
        ("(imag-part 1@9007199254740993)", -0.9034039880133538),
    ] {
        close_to(program, expected);
    }
}

#[test]
fn polar_radius_retains_tiny_component_on_both_sides_of_quarter_turn() {
    // floor((pi/2)*2^1200) computed independently by the JVM test.
    let numerator = concat!(
        "#x1921fb54442d18469898cc51701b839a252049c1114cf98e804177d4c76273644a29410f31c680",
        "9bbdf2a33679a748636605614dbe4be286e9fc26adadaa3848bc90b6aecc4bcfd8de89885d34c6fd",
        "ad617feb96de80d6fdbdc70d7f6b5133f4b5d3e4822f8963fcc9250cca3d9c8b67b8400f97142c77",
        "e0b31b4906c38aba734d22c7f51fa499ebf06caba47b9475b2c38c5e6ac410a"
    );
    for (numerator, component_bits, tangent) in [
        (numerator.to_string(), 4153637066544660956, f64::INFINITY),
        (
            format!("(+ {numerator} 1)"),
            0xb996a230956b7c48,
            f64::NEG_INFINITY,
        ),
    ] {
        let angle = format!("(/ {numerator} (expt 2 1200))");
        close_to(
            &format!("(real-part (make-polar (expt 2 1100) {angle}))"),
            f64::from_bits(component_bits),
        );
        close_to(&format!("(tan {angle})"), tangent);
    }
}

#[test]
fn exact_complex_exponential_and_sine_reduce_the_unrounded_phase() {
    for (op, input, re, im) in [
        (
            "exp",
            "(make-rectangular 0 (expt 2 1024))",
            0.36577420712042863,
            -0.9307036206040147,
        ),
        (
            "sin",
            "(make-rectangular (expt 2 1024) 1)",
            -1.436150733706489,
            0.42985828481204275,
        ),
    ] {
        close_to(&format!("(real-part ({op} {input}))"), re);
        close_to(&format!("(imag-part ({op} {input}))"), im);
    }
}

#[test]
fn exact_complex_tangent_retains_the_small_real_component() {
    for sign in [-1, 1] {
        let input = format!("(tan (make-rectangular 3 (/ {} 3)))", sign * 58);
        close_to(&format!("(real-part {input})"), -9.006592630354538e-18);
        close_to(&format!("(imag-part {input})"), f64::from(sign));
    }
}

#[test]
fn complex_growth_preserves_a_finite_component_when_its_partner_overflows() {
    for (op, input, im) in [
        (
            "cos",
            "(make-rectangular (expt 2 -1200) 830)",
            -0.08460483586368675,
        ),
        (
            "exp",
            "(make-rectangular 830 (expt 2 -1200))",
            0.1692096717273735,
        ),
    ] {
        close_to(&format!("(real-part ({op} {input}))"), f64::INFINITY);
        close_to(&format!("(imag-part ({op} {input}))"), im);
    }
}

#[test]
fn exact_complex_hyperbolic_cosine_preserves_the_jvm_low_bits() {
    value(
        "(define (bits x)
              (let ((bytes (make-bytevector 8)))
                (bytevector-ieee-double-set! bytes 0 x (endianness big))
                (bytevector-u64-ref bytes 0 (endianness big))))
           (let ((z (make-rectangular (/ 11 17) (/ 60 97))))
             (map bits (list (real-part (sin z)) (real-part (cos z)) (imag-part (tan z)))))",
        "(4604677464551545216 4606780923962362879 4604812373206583260)",
    );
}

#[test]
fn explicit_precision_is_the_least_width_preserving_each_component() {
    for (expression, expected) in [
        ("(number->string 1.0 10 1)", "1.0|1"),
        ("(number->string 1.5 10 1)", "1.5|2"),
        ("(number->string 1.1 10 1)", "1.1|52"),
        ("(number->string 1.5 10 54)", "1.5|54"),
        ("(number->string -0.0 10 1)", "-0.0|1"),
        ("(number->string 1.0+1.5i 10 1)", "1.0|1+1.5|2i"),
        ("(number->string 1.0+inf.0i 10 1)", "1.0|1+inf.0i"),
        ("(number->string +inf.0 10 1)", "+inf.0"),
        ("(number->string +nan.0 10 1)", "+nan.0"),
    ] {
        value(
            &format!(
                "(string=? {expression} {})",
                Datum::String(expected.into()).write()
            ),
            "#t",
        );
    }
}

#[test]
fn nondecimal_inexact_output_keeps_single_prefix_and_signed_zero() {
    for (expression, expected) in [
        ("(number->string 0.5 16)", "#i1/2"),
        ("(number->string -0.0 2)", "#i-0"),
        ("(number->string 1.5-0.0i 16)", "#i3/2-0i"),
    ] {
        value(
            &format!(
                "(string=? {expression} {})",
                Datum::String(expected.into()).write()
            ),
            "#t",
        );
    }
}

#[test]
fn every_inexact_integer_and_fraction_prefix_retains_negative_zero() {
    for prefix in ["#i", "#i#b", "#i#o", "#i#d", "#i#x"] {
        for zero in ["-0", "-00", "-0/1"] {
            let source = format!("{prefix}{zero}");
            let parsed = read(&source, &Limits::default()).unwrap();
            assert_eq!(parsed.len(), 1);
            let Datum::Number(Number::Inexact(number)) = &parsed[0] else {
                panic!("{source}: {parsed:?}")
            };
            assert_eq!(number.to_bits(), (-0.0_f64).to_bits(), "{source}");
            value(
                &format!("(string->number {})", Datum::String(source).write()),
                "-0.0",
            );
        }
    }
}

fn inverse_circular_result(vm: &mut Vm, program: &str) -> f64 {
    let result = vm.eval(program).unwrap();
    let datum = vm.export_value(&result.objects[0]).unwrap();
    let Datum::Number(Number::Inexact(n)) = datum else {
        panic!("expected inexact real for {program}, got {datum:?}");
    };
    n
}

#[test]
fn inverse_circular_exact_offsets_survive_rounding() {
    let mut vm = Vm::default();
    for (power, expected) in [
        (-80, libm::scalbn(core::f64::consts::SQRT_2, -40)),
        (-1200, libm::scalbn(core::f64::consts::SQRT_2, -600)),
        (-2149, f64::from_bits(1)),
    ] {
        for term in [
            "(acos (- 1 d))",
            "(imag-part (acos (+ 1 d)))",
            "(- (imag-part (asin (+ 1 d))))",
            "(imag-part (asin (- -1 d)))",
            "(- (imag-part (acos (- -1 d))))",
        ] {
            let program = format!("(import (rnrs)) (let ((d (expt 2 {power}))) {term})");
            let actual = inverse_circular_result(&mut vm, &program);
            let max_ulps = if power == -2149 { 0 } else { 2 };
            assert!(
                actual.to_bits().abs_diff(expected.to_bits()) <= max_ulps,
                "{program}: {actual}"
            );
        }
    }
}

#[test]
fn exact_complex_inverse_circular_quadrants_and_height() {
    let mut vm = Vm::default();
    let height = 400.0 * libm::log(10.0) + 1.5 * libm::log(2.0);
    for x in [-1, 1] {
        for y in [-1, 1] {
            let z = format!("(let ((u (expt 10 400))) (make-rectangular (* {x} u) (* {y} u)))");
            for (part, op, expected) in [
                (
                    "real-part",
                    "asin",
                    f64::from(x) * core::f64::consts::FRAC_PI_4,
                ),
                ("imag-part", "asin", f64::from(y) * height),
                (
                    "real-part",
                    "acos",
                    f64::from(2 - x) * core::f64::consts::FRAC_PI_4,
                ),
                ("imag-part", "acos", -f64::from(y) * height),
            ] {
                let program = format!("(import (rnrs)) ({part} ({op} {z}))");
                let actual = inverse_circular_result(&mut vm, &program);
                assert!(
                    actual.to_bits().abs_diff(expected.to_bits()) <= 3,
                    "{program}: {actual}"
                );
            }
        }
    }
}

#[test]
fn exact_complex_inverse_circular_branch_displacements() {
    let mut vm = Vm::default();
    for power in [-1200, -2148] {
        let component = libm::scalbn(1.0, power / 2);
        for y in [-1, 1] {
            let z = format!("(make-rectangular 1 (* {y} (expt 2 {power})))");
            for (part, op, expected) in [
                ("imag-part", "asin", f64::from(y) * component),
                ("real-part", "acos", component),
                ("imag-part", "acos", -f64::from(y) * component),
            ] {
                let program = format!("(import (rnrs)) ({part} ({op} {z}))");
                let actual = inverse_circular_result(&mut vm, &program);
                let tolerance = if component == f64::from_bits(1) {
                    0.0
                } else {
                    2.0 * (f64::from_bits(component.to_bits() + 1) - component)
                };
                assert!(
                    (actual - expected).abs() <= tolerance,
                    "{program}: {actual}"
                );
            }
        }
    }
}

#[test]
fn inverse_circular_negative_abscissa_keeps_the_jvm_quadrant_rounding() {
    let mut vm = Vm::default();
    // The exact fraction enters the same scaled atan2 path as the inverse cosine.
    let upper = core::f64::consts::FRAC_PI_2.to_bits() + 1;
    for sign in [-1, 1] {
        let program = format!(
            "(import (rnrs)) (real-part (acos (make-rectangular -1/3 (* {sign} (expt 2 100)))))"
        );
        assert_eq!(inverse_circular_result(&mut vm, &program).to_bits(), upper);
    }
}

#[test]
fn inverse_circular_real_and_explicit_zero_branch_sides() {
    value(
        "(and (for-all (lambda (x)
          (and (< (imag-part (asin x)) 0) (> (imag-part (acos x)) 0)
               (> (imag-part (asin (- x))) 0) (< (imag-part (acos (- x))) 0)))
          '(2 2.0 1.5 +inf.0))
          (> (imag-part (asin 2.0+0.0i)) 0) (< (imag-part (asin 2.0-0.0i)) 0)
          (< (imag-part (acos 2.0+0.0i)) 0) (> (imag-part (acos 2.0-0.0i)) 0)
          (eqv? (asin -0.0) -0.0) (nan? (acos +nan.0)))",
        "#t",
    );
    for (arg, expected) in [
        ("(expt 10 400)", 400.0 * libm::log(10.0) + libm::log(2.0)),
        ("2", libm::log(2.0 + libm::sqrt(3.0))),
    ] {
        let program = format!("(import (rnrs)) (imag-part (acos {arg}))");
        let actual = inverse_circular_result(&mut Vm::default(), &program);
        assert!(
            actual.to_bits().abs_diff(expected.to_bits()) <= 3,
            "{program}: {actual}"
        );
    }
}

#[test]
fn polar_projection_scales_before_rounding_extreme_exact_inputs() {
    let setup = "(define h (expt 2 1100)) (define t (/ 1 h))
                 (define (im radius theta) (imag-part (make-polar radius theta)))";
    value(
        &format!(
            "{setup} (list (im h t) (im h (- t)) (im (- h) t) (im (- h) (- t))
        (im h 0.0) (im h -0.0) (im (- h) 0.0) (im (- h) -0.0))"
        ),
        "(1.0 -1.0 -1.0 1.0 0.0 -0.0 -0.0 0.0)",
    );
    value(
        &format!(
            r#"{setup}
        (define literal (string-append (number->string h) "@1/" (number->string h)))
        (list (= (im h (inexact (/ 1 (expt 2 1050)))) (expt 2 50))
              (= (im (inexact (expt 2 100)) t) (expt 2 -1000))
              (= (im (expt 2 1024) 0.25) (* (expt 2 1023) (* 2.0 (sin 0.25))))
              (= (imag-part (string->number literal)) 1.0)
              (= (imag-part (read (open-string-input-port literal))) 1.0))"#
        ),
        "(#t #t #t #t #t)",
    );
}

#[test]
fn exact_polar_syntax_rejects_inexact_results_and_preserves_exact_zero() {
    for source in ["#e1@1", "#e1.0@1", "#e1@1.1|2"] {
        assert_eq!(
            read(source, &Limits::default()).unwrap_err().kind,
            ErrorKind::Reader,
            "{source}"
        );
        value(
            &format!("(string->number {})", Datum::String(source.into()).write()),
            "#f",
        );
    }
    for source in ["#e0@1", "#e0.0@-1"] {
        value(
            &format!("(string->number {})", Datum::String(source.into()).write()),
            "0",
        );
    }
    value("(string->number \"#e1.5@0\")", "3/2");
}

#[test]
fn every_zero_denominator_remains_invalid_with_inexact_prefixes() {
    for source in ["1/0", "#i1/0", "#i0/0", "#i#x-f/0", "#i1/0+1i"] {
        assert_eq!(
            read(source, &Limits::default()).unwrap_err().kind,
            ErrorKind::Reader,
            "{source}"
        );
        value(
            &format!("(string->number {})", Datum::String(source.into()).write()),
            "#f",
        );
    }
}
