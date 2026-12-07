use crate::{Number, Vm, bitwise_contract_tests::Random, primitives::Action};
use alloc::{
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed};

// 小分数 oracle 只使用 i128 的约分和交叉乘法，与运行时 BigRational 独立。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Fraction {
    n: i128,
    d: i128,
}
impl Fraction {
    fn new(mut n: i128, mut d: i128) -> Self {
        assert_ne!(d, 0);
        if d < 0 {
            n = -n;
            d = -d;
        }
        let (mut a, mut b) = (n.abs(), d);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        Self { n: n / a, d: d / a }
    }
    fn add(self, b: Self) -> Self {
        Self::new(self.n * b.d + b.n * self.d, self.d * b.d)
    }
    fn neg(self) -> Self {
        Self::new(-self.n, self.d)
    }
    fn sub(self, b: Self) -> Self {
        self.add(b.neg())
    }
    fn mul(self, b: Self) -> Self {
        Self::new(self.n * b.n, self.d * b.d)
    }
    fn div(self, b: Self) -> Self {
        Self::new(self.n * b.d, self.d * b.n)
    }
    fn floor(self) -> i128 {
        self.n.div_euclid(self.d)
    }
    fn ceil(self) -> i128 {
        -self.neg().floor()
    }
    fn number(self) -> Number {
        Number::Exact(BigRational::new(self.n.into(), self.d.into()))
    }
    fn text(self) -> String {
        if self.d == 1 {
            self.n.to_string()
        } else {
            format!("{}/{}", self.n, self.d)
        }
    }
}
fn fraction(random: &mut Random) -> Fraction {
    Fraction::new(
        random.bound(2001) as i128 - 1000,
        random.bound(40) as i128 + 1,
    )
}
fn invoke(vm: &mut Vm, name: &str, args: Vec<Number>) -> Vec<Number> {
    if vm.heap.live > 25000 {
        vm.collect_garbage();
    }
    let args = args
        .into_iter()
        .map(|n| vm.num(n))
        .collect::<crate::Result<Vec<_>>>()
        .unwrap();
    let values = match crate::primitives::call(vm, name, args).unwrap() {
        Action::Return(values) => values,
        _ => panic!("unexpected numeric action"),
    };
    values.iter().map(|v| vm.number(v).unwrap()).collect()
}
fn same(vm: &mut Vm, source: &str, expected: &str) {
    assert_eq!(
        vm.eval(&format!("(import (rnrs)) {source}"))
            .unwrap()
            .values,
        [expected],
        "{source}"
    );
}
fn rejected(vm: &mut Vm, source: &str) {
    same(
        vm,
        &format!("(guard (c ((assertion-violation? c) #t) (else #f)) {source} #f)"),
        "#t",
    );
}
#[test]
fn all_numeric_call_shapes_and_operand_domains() {
    let rows = [
        (
            "number? complex? real? rational? integer? real-valued? rational-valued? integer-valued?",
            1,
            Some(1),
            "3",
            true,
        ),
        (
            "exact? inexact? exact inexact zero? positive? negative? finite? infinite? nan? abs",
            1,
            Some(1),
            "3",
            false,
        ),
        ("odd? even? numerator denominator", 1, Some(1), "3", false),
        ("= < > <= >=", 2, None, "1 2 3", false),
        ("min max", 1, None, "1 2 3", false),
        ("+ * gcd lcm", 0, None, "1 2 3", false),
        ("- /", 1, None, "1 2 3", false),
        (
            "div mod div0 mod0 div-and-mod div0-and-mod0",
            2,
            Some(2),
            "13/2 3/2",
            false,
        ),
        ("floor ceiling truncate round", 1, Some(1), "3/2", false),
        ("rationalize", 2, Some(2), "3/10 1/10", false),
        ("exp sin cos tan asin acos sqrt", 1, Some(1), "1/2", false),
        ("log atan", 1, Some(2), "2 3", false),
        ("exact-integer-sqrt", 1, Some(1), "42", false),
        ("expt", 2, Some(2), "2 3", false),
        ("make-rectangular make-polar", 2, Some(2), "2 3", false),
        (
            "real-part imag-part magnitude angle",
            1,
            Some(1),
            "2+3i",
            false,
        ),
        ("number->string", 1, Some(3), "1.5 10 20", false),
        ("string->number", 1, Some(2), "\"12\" 10", false),
    ];
    let mut vm = Vm::default();
    for (names, min, max, sample, predicate) in rows {
        for name in names.split_whitespace() {
            let args = sample.split_whitespace().collect::<Vec<_>>();
            same(
                &mut vm,
                &format!("(call-with-values (lambda () ({name} {sample})) (lambda results #t))"),
                "#t",
            );
            if min > 0 {
                rejected(&mut vm, &format!("({name} {})", args[..min - 1].join(" ")));
            }
            if let Some(max) = max {
                rejected(
                    &mut vm,
                    &format!("({name} {})", vec!["1"; max + 1].join(" ")),
                );
            }
            if !predicate {
                for position in 0..args.len() {
                    let mut invalid = args.clone();
                    invalid[position] = "#f";
                    rejected(&mut vm, &format!("({name} {})", invalid.join(" ")));
                }
            }
        }
    }
}
#[test]
fn exact_fraction_arithmetic_matches_independent_equations() {
    let mut vm = Vm::default();
    let mut random = Random::new(763825);
    for _ in 0..400 {
        let (x, y) = (fraction(&mut random), fraction(&mut random));
        for op in ["+", "-", "*", "/"] {
            if op == "/" && y.n == 0 {
                continue;
            }
            let expected = match op {
                "+" => x.add(y),
                "-" => x.sub(y),
                "*" => x.mul(y),
                _ => x.div(y),
            };
            assert_eq!(
                invoke(&mut vm, op, vec![x.number(), y.number()])[0].write(),
                expected.text()
            );
        }
    }
    for source in ["(/ 1 0)", "(/ 0)"] {
        rejected(&mut vm, source);
    }
}
#[test]
fn exact_complex_arithmetic_matches_cartesian_equations() {
    let mut vm = Vm::default();
    let mut random = Random::new(181953);
    for _ in 0..160 {
        let (a, c, d, e) = (
            fraction(&mut random),
            fraction(&mut random),
            fraction(&mut random),
            fraction(&mut random),
        );
        let x = Number::rectangular(a.number(), c.number()).unwrap();
        let y = Number::rectangular(d.number(), e.number()).unwrap();
        for op in ["+", "-", "*", "/"] {
            let (re, im) = match op {
                "+" => (a.add(d), c.add(e)),
                "-" => (a.sub(d), c.sub(e)),
                "*" => (a.mul(d).sub(c.mul(e)), a.mul(e).add(c.mul(d))),
                _ => {
                    let norm = d.mul(d).add(e.mul(e));
                    if norm.n == 0 {
                        continue;
                    }
                    (
                        a.mul(d).add(c.mul(e)).div(norm),
                        c.mul(d).sub(a.mul(e)).div(norm),
                    )
                }
            };
            let actual = invoke(&mut vm, op, vec![x.clone(), y.clone()]).remove(0);
            assert!(actual.is_exact());
            let parts = if let Number::Complex(parts) = actual {
                *parts
            } else {
                (actual, Number::integer(0))
            };
            assert_eq!(parts.0.write(), re.text());
            assert_eq!(parts.1.write(), im.text());
        }
    }
}
#[test]
fn rational_division_matches_independent_interval_model() {
    let mut vm = Vm::default();
    let mut random = Random::new(486133);
    for _ in 0..500 {
        let (x, y) = (fraction(&mut random), fraction(&mut random));
        if y.n == 0 {
            continue;
        }
        let magnitude = if y.n < 0 { y.neg() } else { y };
        for balanced in [false, true] {
            let mut q = x.div(magnitude).floor();
            let mut r = x.sub(magnitude.mul(Fraction::new(q, 1)));
            if balanced && 2 * r.n * magnitude.d >= magnitude.n * r.d {
                q += 1;
                r = r.sub(magnitude);
            }
            if y.n < 0 {
                q = -q;
            }
            let suffix = if balanced { "0" } else { "" };
            assert_eq!(
                invoke(
                    &mut vm,
                    &format!("div{suffix}"),
                    vec![x.number(), y.number()]
                )[0]
                .write(),
                q.to_string()
            );
            assert_eq!(
                invoke(
                    &mut vm,
                    &format!("mod{suffix}"),
                    vec![x.number(), y.number()]
                )[0]
                .write(),
                r.text()
            );
            let both = invoke(
                &mut vm,
                if balanced {
                    "div0-and-mod0"
                } else {
                    "div-and-mod"
                },
                vec![x.number(), y.number()],
            );
            assert_eq!(both.len(), 2);
            assert_eq!(both[0].write(), q.to_string());
            assert_eq!(both[1].write(), r.text());
        }
    }
}
#[test]
fn rounding_and_rational_parts_match_small_integer_models() {
    let mut vm = Vm::default();
    for n in -48i128..=48 {
        for d in 1..=12 {
            let x = Fraction::new(n, d);
            let q = n / d;
            let r = n % d;
            let round = if 2 * r.abs() > d || 2 * r.abs() == d && q % 2 != 0 {
                q + n.signum()
            } else {
                q
            };
            for (op, expected) in [
                ("floor", x.floor()),
                ("ceiling", x.ceil()),
                ("truncate", q),
                ("round", round),
                ("numerator", x.n),
                ("denominator", x.d),
            ] {
                assert_eq!(
                    invoke(&mut vm, op, vec![x.number()])[0].write(),
                    expected.to_string()
                );
            }
        }
    }
}
#[test]
fn rationalize_matches_smallest_denominator_search() {
    let mut vm = Vm::default();
    let mut random = Random::new(784421);
    for _ in 0..200 {
        let x = Fraction::new(random.bound(81) as i128 - 40, random.bound(12) as i128 + 1);
        let t = Fraction::new(random.bound(9) as i128, random.bound(20) as i128 + 1);
        let (lo, hi) = (x.sub(t), x.add(t));
        let mut expected = None;
        for q in 1..=40 {
            let scale = Fraction::new(q, 1);
            let (first, last) = (lo.mul(scale).ceil(), hi.mul(scale).floor());
            if first <= last {
                let p = if first > 0 {
                    first
                } else if last < 0 {
                    last
                } else {
                    0
                };
                expected = Some(Fraction::new(p, q));
                break;
            }
        }
        let expected = expected.unwrap();
        for tolerance in [t, t.neg()] {
            assert_eq!(
                invoke(&mut vm, "rationalize", vec![x.number(), tolerance.number()])[0].write(),
                expected.text()
            );
        }
    }
}
#[test]
fn gcd_lcm_match_euclid_and_validate_after_short_circuit() {
    let mut vm = Vm::default();
    let mut random = Random::new(449535);
    for _ in 0..300 {
        let (x, y) = (
            random.bound(2001) as i64 - 1000,
            random.bound(2001) as i64 - 1000,
        );
        let (mut a, mut c) = (x.abs(), y.abs());
        while c != 0 {
            (a, c) = (c, a % c);
        }
        let lcm = if a == 0 { 0 } else { (x * y).abs() / a };
        for (op, expected) in [("gcd", a), ("lcm", lcm)] {
            assert_eq!(
                invoke(&mut vm, op, vec![Number::integer(x), Number::integer(y)])[0].write(),
                expected.to_string()
            );
        }
    }
    for source in ["(lcm 0 #f)", "(gcd 1 #f)"] {
        rejected(&mut vm, source);
    }
}
#[test]
fn exact_powers_and_integer_roots_retain_both_values() {
    let mut vm = Vm::default();
    for n in -5i64..=5 {
        for exponent in -8i64..=8 {
            if n == 0 && exponent < 0 {
                continue;
            }
            let power = (n as i128).pow(exponent.unsigned_abs() as u32);
            let expected = if exponent < 0 {
                Fraction::new(1, power)
            } else {
                Fraction::new(power, 1)
            };
            assert_eq!(
                invoke(
                    &mut vm,
                    "expt",
                    vec![Number::integer(n), Number::integer(exponent)]
                )[0]
                .write(),
                expected.text()
            );
        }
    }
    let mut random = Random::new(58442);
    for _ in 0..150 {
        let n = random.integer(512);
        let values = invoke(
            &mut vm,
            "exact-integer-sqrt",
            vec![Number::Exact(BigRational::from_integer(n.clone()))],
        );
        assert_eq!(values.len(), 2);
        let (s, t) = (
            values[0].as_integer().unwrap(),
            values[1].as_integer().unwrap(),
        );
        assert!(!s.is_negative() && !t.is_negative());
        assert_eq!(&s * &s + t, n);
        assert!(n < (&s + BigInt::one()).pow(2));
    }
}
#[test]
fn integer_valued_predicates_classify_exact_objects_before_rounding() {
    let mut vm = Vm::default();
    for exponent in [16, 53, 100, 400] {
        for expression in [
            format!("(/ 1 (expt 10 {exponent}))"),
            format!("(/ -1 (expt 10 {exponent}))"),
            format!("(/ (+ (expt 10 {exponent}) 1) (expt 10 {exponent}))"),
            format!("(/ (- (expt 10 {exponent}) 1) (expt 10 {exponent}))"),
            format!("(/ (+ (expt 10 {exponent}) 1) 2)"),
        ] {
            for value in [
                expression.clone(),
                format!("(make-rectangular {expression} 0)"),
            ] {
                same(
                    &mut vm,
                    &format!(
                        "(let ((x {value})) (list (real-valued? x) (rational-valued? x) (integer-valued? x) (integer? x)))"
                    ),
                    "(#t #t #f #f)",
                );
                same(&mut vm, "42", "42");
            }
        }
    }
    for (expression, expected) in [
        ("(expt 10 400)", "(#t #t #t)"),
        ("(make-rectangular 3 0.0)", "(#t #t #t)"),
        ("(make-rectangular (/ 1 (expt 10 400)) 0.0)", "(#t #t #t)"),
        ("(make-rectangular (expt 10 400) 0.0)", "(#t #f #f)"),
        ("-0.0", "(#t #t #t)"),
        ("+inf.0", "(#t #f #f)"),
        ("+nan.0", "(#t #f #f)"),
        ("1+2i", "(#f #f #f)"),
        ("#f", "(#f #f #f)"),
    ] {
        same(
            &mut vm,
            &format!(
                "(let ((x {expression})) (list (real-valued? x) (rational-valued? x) (integer-valued? x)))"
            ),
            expected,
        );
        same(&mut vm, "42", "42");
    }
}

#[test]
fn domain_errors_and_every_late_comparison_operand() {
    let mut vm = Vm::default();
    for name in ["=", "<", ">", "<=", ">="] {
        rejected(&mut vm, &format!("({name} 3 2 #f)"));
    }
    for source in [
        "(min +nan.0 #f)",
        "(max +nan.0 #f)",
        "(numerator +inf.0)",
        "(denominator +nan.0)",
    ] {
        rejected(&mut vm, source);
    }
    for value in ["+inf.0", "-inf.0", "+nan.0", "1.0+nan.0i"] {
        same(
            &mut vm,
            &format!(
                "(guard (c ((implementation-restriction-violation? c) #t) (else #f)) (exact {value}) #f)"
            ),
            "#t",
        );
    }
    for op in ["div", "mod", "div0", "mod0", "div-and-mod", "div0-and-mod0"] {
        rejected(&mut vm, &format!("({op} 3 0)"));
        rejected(&mut vm, &format!("({op} 3+0.0i 2)"));
    }
    for op in ["odd?", "even?", "gcd", "lcm"] {
        for x in ["1/2", "0.5", "+inf.0", "+nan.0", "3+0.0i"] {
            rejected(&mut vm, &format!("({op} {x})"));
        }
    }
    for x in ["-1", "1.0", "1/2", "1+i"] {
        rejected(&mut vm, &format!("(exact-integer-sqrt {x})"));
    }
    for source in ["(log 0)", "(log 2 0)"] {
        rejected(&mut vm, source);
    }
}

#[test]
fn undefined_inexact_division_returns_one_or_two_nans() {
    let mut vm = Vm::default();
    for op in ["div", "mod", "div0", "mod0", "div-and-mod", "div0-and-mod0"] {
        let expected = if op.contains("-and-") {
            "(#t #t)"
        } else {
            "(#t)"
        };
        for args in [
            "3 0.0",
            "3 -0.0",
            "3.0 0",
            "0.0 0.0",
            "+inf.0 3",
            "-inf.0 3",
            "+nan.0 3",
            "2 +nan.0",
            "+inf.0 -inf.0",
        ] {
            same(
                &mut vm,
                &format!(
                    "(call-with-values (lambda () ({op} {args})) (lambda values (map nan? values)))"
                ),
                expected,
            );
        }
    }
}
