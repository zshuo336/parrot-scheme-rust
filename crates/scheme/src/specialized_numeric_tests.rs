use crate::{ErrorKind, Number, Result, Vm, heap::Value, primitives::Action};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use num_bigint::BigInt;
use num_traits::{One, Signed, Zero};

struct Random(u64);
impl Random {
    fn new(seed: u64) -> Self {
        Self((seed ^ 0x5deece66d) & ((1 << 48) - 1))
    }
    fn next(&mut self) -> i64 {
        self.0 = self.0.wrapping_mul(0x5deece66d).wrapping_add(11) & ((1 << 48) - 1);
        (self.0 >> 16) as u32 as i32 as i64
    }
    fn long(&mut self) -> i64 {
        (self.next() << 32).wrapping_add(self.next())
    }
}
fn invoke(vm: &mut Vm, name: &str, args: Vec<Number>, fl: bool) -> Result<Vec<Value>> {
    if vm.heap.live > 25000 {
        vm.collect_garbage();
    }
    let names = if fl {
        crate::flonums::NAMES
    } else {
        crate::integers::NAMES
    };
    assert!(names.contains(&name), "missing procedure {name}");
    let args = args
        .into_iter()
        .map(|n| vm.num(n))
        .collect::<Result<Vec<_>>>()?;
    let action = if fl {
        crate::flonums::call(vm, name, args)?
    } else {
        crate::integers::call(vm, name, args)?
    };
    match action {
        Action::Return(values) => Ok(values),
        _ => panic!("unexpected numeric action"),
    }
}
fn fx(vm: &mut Vm, name: &str, args: &[i64]) -> Result<Vec<BigInt>> {
    let values = invoke(
        vm,
        name,
        args.iter().copied().map(Number::integer).collect(),
        false,
    )?;
    values.iter().map(|v| vm.number(v)?.as_integer()).collect()
}
fn fl(vm: &mut Vm, name: &str, args: &[f64]) -> Vec<f64> {
    let values = invoke(
        vm,
        name,
        args.iter().copied().map(Number::Inexact).collect(),
        true,
    )
    .unwrap();
    values
        .iter()
        .map(|v| match vm.number(v).unwrap() {
            Number::Inexact(n) => n,
            n => panic!("expected flonum, got {n:?}"),
        })
        .collect()
}
fn ieee(expected: f64, actual: f64) {
    if expected.is_nan() {
        assert!(actual.is_nan());
    } else {
        assert_eq!(
            expected.to_bits(),
            actual.to_bits(),
            "{expected:?} != {actual:?}"
        );
    }
}
fn same(vm: &mut Vm, source: &str, expected: &str) {
    assert_eq!(
        vm.eval_named(
            "specialized-numeric.ss",
            &format!("(import (rnrs)) {source}")
        )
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
fn fixnum_metadata_and_comparisons() {
    let mut vm = Vm::default();
    same(
        &mut vm,
        "(list (fixnum-width) (least-fixnum) (greatest-fixnum) (fixnum? (least-fixnum)) (fixnum? (greatest-fixnum)) (fixnum? (- (least-fixnum) 1)) (fixnum? (+ (greatest-fixnum) 1)) (fixnum? 1.0) (fixnum? #f))",
        "(61 -1152921504606846976 1152921504606846975 #t #t #f #f #f #f)",
    );
    for n in [-(1 << 60), -3, -1, 0, 1, 2, (1 << 60) - 1] {
        for (name, expected) in [
            ("fxzero?", n == 0),
            ("fxpositive?", n > 0),
            ("fxnegative?", n < 0),
            ("fxodd?", n % 2 != 0),
            ("fxeven?", n % 2 == 0),
        ] {
            assert_eq!(
                invoke(&mut vm, name, vec![Number::integer(n)], false).unwrap(),
                [Value::Boolean(expected)]
            );
        }
        for name in ["fxmin", "fxmax"] {
            assert_eq!(fx(&mut vm, name, &[n]).unwrap(), [BigInt::from(n)]);
        }
    }
    same(
        &mut vm,
        "(list (fx=? 2 2 2) (fx<? -3 0 8) (fx>? 8 0 -3) (fx<=? 0 0 8) (fx>=? 8 0 0) (fx<? 8 0 -3) (fx=? 2 2 3) (fxmin 8 0 -3) (fxmax 8 0 -3))",
        "(#t #t #t #t #t #f #f -3 8)",
    );
}
#[test]
fn fixnum_arithmetic_and_carry_independent_reconstruction() {
    let mut vm = Vm::default();
    let mut random = Random::new(943813);
    let modulus = BigInt::one() << 61usize;
    let half = &modulus >> 1usize;
    for _ in 0..600 {
        let (x, y, z) = (random.long() >> 3, random.long() >> 3, random.long() >> 3);
        let (a, b, c) = (BigInt::from(x), BigInt::from(y), BigInt::from(z));
        for op in ['+', '-', '*'] {
            let simple = match op {
                '+' => &a + &b,
                '-' => &a - &b,
                _ => &a * &b,
            };
            let actual = fx(&mut vm, &format!("fx{op}"), &[x, y]);
            if simple >= -&half && simple < half {
                assert_eq!(actual.unwrap(), core::slice::from_ref(&simple));
            } else {
                assert_eq!(actual.unwrap_err().kind, ErrorKind::Unsupported);
            }
            let total = if op == '-' {
                &simple - &c
            } else {
                &simple + &c
            };
            let shifted = &total + &half;
            let mut high = &shifted / &modulus;
            if shifted.is_negative() && !(&shifted % &modulus).is_zero() {
                high -= 1;
            }
            let low = &total - &high * &modulus;
            assert_eq!(
                fx(&mut vm, &format!("fx{op}/carry"), &[x, y, z]).unwrap(),
                [low, high]
            );
        }
    }
    same(&mut vm, "(list (fx- -4) (fx- 4))", "(4 -4)");
}
#[test]
fn fixnum_division_independent_euclidean_model() {
    let mut vm = Vm::default();
    for x in -40i64..=40 {
        for y in -12i64..=12 {
            if y == 0 {
                continue;
            }
            for balanced in [false, true] {
                let mut remainder = x.rem_euclid(y.abs());
                if balanced && 2 * remainder >= y.abs() {
                    remainder -= y.abs();
                }
                let quotient = (x - remainder) / y;
                let suffix = if balanced { "0" } else { "" };
                assert_eq!(
                    fx(&mut vm, &format!("fxdiv{suffix}"), &[x, y]).unwrap(),
                    [BigInt::from(quotient)]
                );
                assert_eq!(
                    fx(&mut vm, &format!("fxmod{suffix}"), &[x, y]).unwrap(),
                    [BigInt::from(remainder)]
                );
                assert_eq!(
                    fx(
                        &mut vm,
                        if balanced {
                            "fxdiv0-and-mod0"
                        } else {
                            "fxdiv-and-mod"
                        },
                        &[x, y]
                    )
                    .unwrap(),
                    [BigInt::from(quotient), BigInt::from(remainder)]
                );
            }
        }
    }
}
#[test]
fn fixnum_logic_fields_and_shifts() {
    let mut vm = Vm::default();
    let mut random = Random::new(163511);
    for _ in 0..500 {
        let (n, m, z) = (random.long() >> 3, random.long() >> 3, random.long() >> 3);
        for (name, args, expected) in [
            ("fxnot", vec![n], !n),
            ("fxand", vec![n, m], n & m),
            ("fxior", vec![n, m], n | m),
            ("fxxor", vec![n, m], n ^ m),
            ("fxif", vec![n, m, z], (n & m) | (!n & z)),
            (
                "fxbit-count",
                vec![n],
                if n < 0 {
                    n.count_ones() as i64 - 65
                } else {
                    n.count_ones() as i64
                },
            ),
            (
                "fxlength",
                vec![n],
                64 - (if n < 0 { !n } else { n }).leading_zeros() as i64,
            ),
            (
                "fxfirst-bit-set",
                vec![n],
                if n == 0 {
                    -1
                } else {
                    n.trailing_zeros() as i64
                },
            ),
        ] {
            assert_eq!(fx(&mut vm, name, &args).unwrap(), [BigInt::from(expected)]);
        }
    }
    same(
        &mut vm,
        "(list (fxand) (fxior) (fxxor) (fxnot 42) (fxand -42 77 255) (fxior 42 77) (fxxor -42 77) (fxif 42 77 -1) (fxbit-count -42) (fxlength -42) (fxfirst-bit-set -40))",
        "(-1 0 0 -43 68 111 -101 -35 -4 6 3)",
    );
    same(
        &mut vm,
        "(list (fxbit-set? -42 60) (fxbit-set? 42 60) (fxcopy-bit 0 59 1) (fxcopy-bit -1 59 0) (fxbit-field -42 1 6) (fxcopy-bit-field -42 1 5 3) (fxrotate-bit-field 42 1 5 1) (fxreverse-bit-field 42 1 5) (fxbit-field -42 5 5) (fxcopy-bit-field -42 5 5 0) (fxreverse-bit-field -42 5 5) (fxrotate-bit-field 1 0 0 0) (fxrotate-bit-field 1 0 4 4))",
        "(#t #f 576460752303423488 -576460752303423489 11 -58 52 52 0 -42 -42 1 1)",
    );
    for n in -127i64..128 {
        for count in 0..12 {
            for (name, c, expected) in [
                ("fxarithmetic-shift-left", count, n << count),
                ("fxarithmetic-shift-right", count, n >> count),
                ("fxarithmetic-shift", -count, n >> count),
            ] {
                assert_eq!(
                    fx(&mut vm, name, &[n, c]).unwrap(),
                    [BigInt::from(expected)]
                );
            }
        }
    }
}

#[derive(Clone)]
struct Call {
    min: usize,
    max: usize,
    args: Vec<String>,
}
fn add(
    calls: &mut BTreeMap<String, Call>,
    prefix: &str,
    names: &str,
    min: usize,
    max: usize,
    sample: &str,
) {
    for name in names.split_whitespace() {
        assert!(
            calls
                .insert(
                    format!("{prefix}{name}"),
                    Call {
                        min,
                        max,
                        args: sample.split_whitespace().map(String::from).collect()
                    }
                )
                .is_none()
        );
    }
}
fn inventory(fl: bool) -> BTreeMap<String, Call> {
    let mut b = BTreeMap::new();
    if !fl {
        add(&mut b, "", "fixnum?", 1, 1, "0");
        add(
            &mut b,
            "",
            "fixnum-width least-fixnum greatest-fixnum",
            0,
            0,
            "",
        );
        add(&mut b, "fx", "=? <? >? <=? >=?", 2, usize::MAX, "1 2 3");
        add(
            &mut b,
            "fx",
            "zero? positive? negative? odd? even? not bit-count length first-bit-set",
            1,
            1,
            "-3",
        );
        add(&mut b, "fx", "min max", 1, usize::MAX, "1 2 3");
        add(&mut b, "fx", "+ *", 2, 2, "3 4");
        add(&mut b, "fx", "-", 1, 2, "3 4");
        add(
            &mut b,
            "fx",
            "div mod div0 mod0 div-and-mod div0-and-mod0",
            2,
            2,
            "13 4",
        );
        add(&mut b, "fx", "+/carry -/carry */carry", 3, 3, "3 4 -12");
        add(&mut b, "fx", "and ior xor", 0, usize::MAX, "1 2 3");
        add(&mut b, "fx", "if", 3, 3, "42 77 -1");
        add(&mut b, "fx", "bit-set?", 2, 2, "42 1");
        add(&mut b, "fx", "copy-bit", 3, 3, "42 1 0");
        add(&mut b, "fx", "bit-field reverse-bit-field", 3, 3, "42 1 5");
        add(
            &mut b,
            "fx",
            "copy-bit-field rotate-bit-field",
            4,
            4,
            "42 1 5 1",
        );
        add(
            &mut b,
            "fx",
            "arithmetic-shift arithmetic-shift-left arithmetic-shift-right",
            2,
            2,
            "3 4",
        );
    } else {
        add(&mut b, "", "flonum? real->flonum", 1, 1, "0.75");
        add(&mut b, "", "fixnum->flonum", 1, 1, "3");
        add(
            &mut b,
            "fl",
            "=? <? >? <=? >=?",
            2,
            usize::MAX,
            "1.0 2.0 3.0",
        );
        add(
            &mut b,
            "fl",
            "integer? zero? positive? negative? odd? even? finite? infinite? nan?",
            1,
            1,
            "-3.0",
        );
        add(&mut b, "fl", "min max", 1, usize::MAX, "1.0 2.0 3.0");
        add(&mut b, "fl", "+ *", 0, usize::MAX, "1.0 2.0 3.0");
        add(&mut b, "fl", "- /", 1, usize::MAX, "1.0 2.0 3.0");
        add(
            &mut b,
            "fl",
            "div mod div0 mod0 div-and-mod div0-and-mod0",
            2,
            2,
            "13.0 4.0",
        );
        add(
            &mut b,
            "fl",
            "numerator denominator abs floor ceiling truncate round exp sin cos tan asin acos sqrt",
            1,
            1,
            "0.75",
        );
        add(&mut b, "fl", "log atan", 1, 2, "0.75 2.0");
        add(&mut b, "fl", "expt", 2, 2, "2.0 3.0");
    }
    b
}
fn domains(fl: bool) {
    let specs = inventory(fl);
    let installed: BTreeSet<_> = if fl {
        crate::flonums::NAMES.iter().copied().collect()
    } else {
        crate::integers::NAMES
            .iter()
            .copied()
            .filter(|n| n.starts_with("fx") || n.starts_with("fixnum") || n.ends_with("-fixnum"))
            .collect()
    };
    assert_eq!(
        specs.keys().map(String::as_str).collect::<BTreeSet<_>>(),
        installed
    );
    let mut vm = Vm::default();
    for (name, call) in specs {
        same(
            &mut vm,
            &format!(
                "(call-with-values (lambda () ({name} {})) (lambda values #t))",
                call.args.join(" ")
            ),
            "#t",
        );
        let valid = if fl { "1.0" } else { "1" };
        if call.min > 0 {
            rejected(
                &mut vm,
                &format!("({name} {})", vec![valid; call.min - 1].join(" ")),
            );
        }
        if call.max < usize::MAX {
            rejected(
                &mut vm,
                &format!("({name} {})", vec![valid; call.max + 1].join(" ")),
            );
        }
        if name == "fixnum?" || name == "flonum?" || call.max == 0 {
            continue;
        }
        let bad: &[&str] = if name == "real->flonum" {
            &["#f", "1+1i", "'symbol"]
        } else if name == "fixnum->flonum" || !fl {
            &[
                "#f",
                "1.0",
                "1/2",
                "1+1i",
                "(expt 2 100)",
                "(- (expt 2 100))",
            ]
        } else {
            &["#f", "1", "1/2", "1+1i"]
        };
        for i in 0..call.args.len() {
            for invalid in bad {
                let mut args = call.args.clone();
                args[i] = invalid.to_string();
                rejected(&mut vm, &format!("({name} {})", args.join(" ")));
            }
        }
    }
}
#[test]
fn every_fixnum_call_shape_and_operand() {
    domains(false);
}
#[test]
fn every_flonum_call_shape_and_operand() {
    domains(true);
}
#[test]
fn fixnum_domain_errors_differ_from_unrepresentable_results() {
    let mut vm = Vm::default();
    for form in [
        "(fxcopy-bit 1 0 2)",
        "(fxbit-set? 0 -1)",
        "(fxbit-field 1 0 61)",
        "(fxcopy-bit-field 1 2 1 0)",
        "(fxreverse-bit-field 1 3 2)",
        "(fxcopy-bit 0 60 1)",
        "(fxcopy-bit -1 60 0)",
        "(fxrotate-bit-field 1 0 0 1)",
        "(fxrotate-bit-field 1 0 4 5)",
        "(fxarithmetic-shift 1 -61)",
        "(fxarithmetic-shift-left 1 -1)",
        "(fxarithmetic-shift-right 1 61)",
        "(fxdiv 1 0)",
        "(fxmod0 1 0)",
    ] {
        rejected(&mut vm, form);
    }
    for form in [
        "(fx+ (greatest-fixnum) 1)",
        "(fx- (least-fixnum))",
        "(fx* (least-fixnum) -1)",
        "(fxdiv (least-fixnum) -1)",
        "(fxdiv0-and-mod0 (least-fixnum) -1)",
        "(fxarithmetic-shift-left 1 60)",
    ] {
        same(
            &mut vm,
            &format!(
                "(guard (c ((implementation-restriction-violation? c) (not (assertion-violation? c))) (else #f)) {form} #f)"
            ),
            "#t",
        );
    }
}

#[test]
fn flonum_predicates_comparisons_and_minmax() {
    let mut vm = Vm::default();
    for (input, integer, finite, infinite, nan) in [
        ("0.0", true, true, false, false),
        ("-0.0", true, true, false, false),
        ("1.0", true, true, false, false),
        ("-3.5", false, true, false, false),
        ("5e-324", false, true, false, false),
        ("1.7976931348623157e308", true, true, false, false),
        ("+inf.0", false, false, true, false),
        ("-inf.0", false, false, true, false),
        ("+nan.0", false, false, false, true),
        ("-nan.0", false, false, false, true),
    ] {
        for (name, expected) in [
            ("flinteger?", integer),
            ("flfinite?", finite),
            ("flinfinite?", infinite),
            ("flnan?", nan),
        ] {
            same(
                &mut vm,
                &format!("({name} {input})"),
                if expected { "#t" } else { "#f" },
            );
        }
    }
    same(
        &mut vm,
        "(list (flonum? 1) (flonum? 1.0) (flonum? #f) (fl=? 0.0 -0.0) (fl<? 0.0 -0.0) (fl=? +nan.0 +nan.0) (fl>=? +nan.0 1.0) (flpositive? +nan.0) (flinteger? -0.0) (flzero? -0.0) (flodd? -3.0) (flnegative? -0.0) (fleven? 1e20) (flinfinite? +inf.0))",
        "(#f #t #f #t #f #f #f #f #t #t #t #f #t #t)",
    );
    same(
        &mut vm,
        "(list (fl<? -1.0 0.0 1.0) (fl>? 1.0 0.0 -1.0) (fl<=? 0.0 0.0 1.0) (fl>=? 1.0 0.0 0.0) (flinteger? +inf.0) (flfinite? 1.0) (flfinite? +nan.0) (flnan? +inf.0))",
        "(#t #t #t #t #f #t #f #f)",
    );
    for (name, args, expected) in [
        ("flmin", vec![0.0, -0.0], -0.0),
        ("flmax", vec![0.0, -0.0], 0.0),
        ("flmin", vec![1.0, f64::NAN], f64::NAN),
        ("flmax", vec![f64::NAN, 1.0], f64::NAN),
        ("flmin", vec![0.75], 0.75),
        ("flmax", vec![0.75], 0.75),
    ] {
        ieee(expected, fl(&mut vm, name, &args)[0]);
    }
}
#[test]
fn trigonometric_large_arguments_match_frozen_strictmath_bits_at_public_entries() {
    let mut vm = Vm::default();
    for (bits, expected) in [
        (0x7e9bf77c6519a9d5u64, 0xbfea16df1a861a96u64),
        (0x470382f827affc00, 0xbfe859de81113080),
    ] {
        for input in [bits, bits | (1 << 63)] {
            let bytes = input.to_be_bytes().map(|n| n.to_string()).join(" ");
            for name in ["flcos", "cos"] {
                let source = format!(
                    "(import (rnrs)) (let* ((x (bytevector-ieee-double-ref (u8-list->bytevector '({bytes})) 0 (endianness big))) (b (make-bytevector 8))) (bytevector-ieee-double-set! b 0 ({name} x) (endianness big)) (bytevector->u8-list b))"
                );
                let expected = format!(
                    "({})",
                    expected.to_be_bytes().map(|n| n.to_string()).join(" ")
                );
                assert_eq!(
                    vm.eval(&source).unwrap().values,
                    [expected],
                    "{name} {input:x}"
                );
                assert_eq!(vm.eval("42").unwrap().values, ["42"]);
            }
        }
    }
}

#[test]
fn flonum_arithmetic_ieee_boundaries() {
    let mut vm = Vm::default();
    for (name, args, expected) in [
        ("fl+", vec![], 0.0),
        ("fl*", vec![], 1.0),
        ("fl+", vec![-0.0], -0.0),
        ("fl*", vec![-0.0], -0.0),
        ("fl-", vec![-0.0], 0.0),
        ("fl/", vec![-0.0], f64::NEG_INFINITY),
        ("fl+", vec![f64::INFINITY, f64::NEG_INFINITY], f64::NAN),
        ("fl*", vec![0.0, f64::INFINITY], f64::NAN),
        ("fl/", vec![0.0, 0.0], f64::NAN),
        ("fl/", vec![1.0, 0.0], f64::INFINITY),
        ("fl/", vec![-1.0, 0.0], f64::NEG_INFINITY),
        (
            "fl*",
            vec![f64::MIN_POSITIVE, f64::from_bits(971u64 << 52)],
            f64::from_bits(1),
        ),
        ("fl/", vec![f64::from_bits(1), 2.0], 0.0),
        ("fl/", vec![-f64::from_bits(1), 2.0], -0.0),
        ("fl+", vec![9007199254740992.0, 1.0], 9007199254740992.0),
        ("fl+", vec![9007199254740994.0, 1.0], 9007199254740996.0),
        ("fl/", vec![12.0, 3.0, 2.0], 2.0),
        ("fl-", vec![1.0, 2.0, 3.0], -4.0),
    ] {
        ieee(expected, fl(&mut vm, name, &args)[0]);
    }
}
#[test]
fn flonum_division_independent_euclidean_model() {
    let mut vm = Vm::default();
    for x in -24i32..=24 {
        for y in -8i32..=8 {
            if y == 0 {
                continue;
            }
            for balanced in [false, true] {
                let mut remainder = x.rem_euclid(y.abs());
                if balanced && 2 * remainder >= y.abs() {
                    remainder -= y.abs();
                }
                let quotient = (x - remainder) / y;
                let suffix = if balanced { "0" } else { "" };
                assert_eq!(
                    fl(&mut vm, &format!("fldiv{suffix}"), &[x as f64, y as f64])[0],
                    quotient as f64
                );
                assert_eq!(
                    fl(&mut vm, &format!("flmod{suffix}"), &[x as f64, y as f64])[0],
                    remainder as f64
                );
                let pair = fl(
                    &mut vm,
                    if balanced {
                        "fldiv0-and-mod0"
                    } else {
                        "fldiv-and-mod"
                    },
                    &[x as f64, y as f64],
                );
                assert_eq!(pair.len(), 2);
                assert_eq!(pair[0], quotient as f64);
                assert_eq!(pair[1], remainder as f64);
            }
        }
    }
    for name in ["fldiv", "flmod", "fldiv0", "flmod0"] {
        ieee(f64::NAN, fl(&mut vm, name, &[1.0, 0.0])[0]);
    }
}
#[test]
fn flonum_rational_parts_and_rounding_modes() {
    let mut vm = Vm::default();
    for (name, arg, expected) in [
        ("flnumerator", 0.75, 3.0),
        ("fldenominator", 0.75, 4.0),
        ("flnumerator", -0.0, -0.0),
        ("fldenominator", -0.0, 1.0),
        ("flnumerator", f64::NEG_INFINITY, f64::NEG_INFINITY),
        ("fldenominator", f64::NEG_INFINITY, 1.0),
        ("flnumerator", f64::NAN, f64::NAN),
        ("fldenominator", f64::NAN, f64::NAN),
        ("flabs", -0.0, 0.0),
        ("flfloor", -3.5, -4.0),
        ("flceiling", -3.5, -3.0),
        ("fltruncate", -3.5, -3.0),
    ] {
        ieee(expected, fl(&mut vm, name, &[arg])[0]);
    }
    for (arg, expected) in [
        (2.5, 2.0),
        (3.5, 4.0),
        (-2.5, -2.0),
        (-3.5, -4.0),
        (-0.25, -0.0),
    ] {
        ieee(expected, fl(&mut vm, "flround", &[arg])[0]);
    }
    for name in ["flfloor", "flceiling", "fltruncate", "flround"] {
        for value in [-0.0, f64::INFINITY, f64::NAN] {
            ieee(value, fl(&mut vm, name, &[value])[0]);
        }
    }
}
#[test]
fn flonum_elementary_identities_domains_and_optional_arguments() {
    let mut vm = Vm::default();
    for name in ["flsin", "fltan", "flasin", "flatan", "flsqrt"] {
        ieee(-0.0, fl(&mut vm, name, &[-0.0])[0]);
    }
    for (name, args, expected) in [
        ("flexp", vec![0.0], 1.0),
        ("flcos", vec![0.0], 1.0),
        ("flacos", vec![1.0], 0.0),
        ("fllog", vec![0.0], f64::NEG_INFINITY),
        ("fllog", vec![1.0], 0.0),
        ("fllog", vec![4.0, 2.0], 2.0),
        ("flexpt", vec![2.0, 3.0], 8.0),
        ("flexpt", vec![2.0, -3.0], 0.125),
        ("flsqrt", vec![-1.0], f64::NAN),
        ("fllog", vec![-1.0], f64::NAN),
        ("flasin", vec![2.0], f64::NAN),
        ("flacos", vec![2.0], f64::NAN),
        ("flexpt", vec![-1.0, 0.5], f64::NAN),
    ] {
        ieee(expected, fl(&mut vm, name, &args)[0]);
    }
    assert!((fl(&mut vm, "flatan", &[1.0, 0.0])[0] - core::f64::consts::FRAC_PI_2).abs() <= 1e-15);
    assert!((fl(&mut vm, "flacos", &[-1.0])[0] - core::f64::consts::PI).abs() <= 1e-15);
}
#[test]
fn conversions_and_invalid_domains() {
    let mut vm = Vm::default();
    same(
        &mut vm,
        "(list (real->flonum 1/2) (fixnum->flonum 3) (real->flonum 1) (real->flonum -0.0) (real->flonum +inf.0) (real->flonum +nan.0))",
        "(0.5 3.0 1.0 -0.0 +inf.0 +nan.0)",
    );
    for form in [
        "(flodd? 1.5)",
        "(fleven? +inf.0)",
        "(flodd? +nan.0)",
        "(real->flonum 1+1i)",
        "(fixnum->flonum 3.0)",
        "(fixnum->flonum (expt 2 100))",
    ] {
        rejected(&mut vm, form);
    }
}
