use num_bigint::BigInt;
use num_traits::One;
use parrot_scheme_rust::{Datum, Number, Vm};

const IMPORT: &str = "(import (rnrs) (rnrs eval) (rnrs mutable-strings)) ";

#[test]
fn utf8_replacement_consumes_jdk_malformed_groups_and_returns_mutable_independent_text() {
    let mut vm = Vm::default();
    for (data, expected) in [
        ("", "()"),
        ("0 65 127", "(0 65 127)"),
        ("239 187 191 65", "(65279 65)"),
        ("240 144 128 128", "(65536)"),
        ("244 143 191 191", "(1114111)"),
        ("237 160 128", "(65533)"),
        ("237 191 191", "(65533)"),
        ("237 160 128 237 176 128", "(65533 65533)"),
        ("237 160", "(65533)"),
        ("237 160 65", "(65533 65)"),
        ("237 160 128 65", "(65533 65)"),
        ("224 128 128", "(65533 65533 65533)"),
        ("240 128 128 128", "(65533 65533 65533 65533)"),
        ("244 144 128 128", "(65533 65533 65533 65533)"),
        ("194", "(65533)"),
        ("226 130", "(65533)"),
        ("240 144 128", "(65533)"),
        (
            "128 191 192 193 245 255",
            "(65533 65533 65533 65533 65533 65533)",
        ),
        ("255 194 162 237 160 128", "(65533 162 65533)"),
    ] {
        let source =
            format!("{IMPORT} (map char->integer (string->list (utf8->string #vu8({data}))))");
        assert_eq!(vm.eval(&source).unwrap().values, [expected], "{data}");
        assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
    }
    assert_eq!(
        vm.eval(&format!(
            "{IMPORT} (let* ((b (bytevector-copy #vu8(237 160 128 65)))
                            (s (utf8->string b)) (t (utf8->string b)))
                       (string-set! s 0 #\\x42)
                       (bytevector-u8-set! b 0 0)
                       (list (map char->integer (string->list s))
                             (map char->integer (string->list t))))"
        ))
        .unwrap()
        .values,
        ["((66 65) (65533 65))"]
    );
    let result = vm.eval("(utf8->string #vu8(237 160 128))").unwrap();
    assert!(vm.value_is_mutable(&result.objects[0]).unwrap());
    assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
}

#[test]
fn intrinsic_bytevector_limits_are_catchable_and_leave_storage_and_vm_reusable() {
    let mut vm = Vm::default();
    for kind in ["uint", "sint"] {
        for (body, expect) in [
            (
                format!("(bytevector-{kind}-ref b 0 (endianness big) 8193)"),
                "assertion",
            ),
            (
                format!("(bytevector-{kind}-set! b 0 0 (endianness little) 8193)"),
                "assertion",
            ),
            (
                format!("(bytevector->{kind}-list b (endianness big) 8193)"),
                "assertion",
            ),
            (
                format!("({kind}-list->bytevector '() (endianness little) 8193)"),
                "accepted",
            ),
            (
                format!(
                    "({kind}-list->bytevector (vector->list (make-vector 129 0)) (endianness big) 8192)"
                ),
                "restriction",
            ),
        ] {
            let source = format!(
                "{IMPORT} (let ((b (make-bytevector 1 7)))
                   (list (guard (c ((implementation-restriction-violation? c) 'restriction)
                                   ((assertion-violation? c) 'assertion) (else 'wrong)) {body} 'accepted)
                         (bytevector->u8-list b)))"
            );
            assert_eq!(
                vm.eval(&source).unwrap().values,
                [format!("({expect} (7))")],
                "{body}"
            );
            assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
        }
        let source = format!(
            "{IMPORT} (list (bytevector-{kind}-ref (make-bytevector 8192 0)
                             0 (endianness big) 8192)
                       (bytevector-length ({kind}-list->bytevector
                         (vector->list (make-vector 128 0)) (endianness little) 8192)))"
        );
        assert_eq!(vm.eval(&source).unwrap().values, ["(0 1048576)"]);
        assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
    }
}

fn value(body: &str) -> Datum {
    let mut vm = Vm::default();
    let result = vm
        .eval_named("bytevector-contract.ss", &format!("{IMPORT}{body}"))
        .unwrap();
    vm.export_value(&result.objects[0]).unwrap()
}
fn eval(body: &str, expected: &str) {
    assert_eq!(value(body).write(), expected, "{body}");
}
fn list(value: Datum) -> Vec<Datum> {
    let Datum::List(items, None) = value else {
        panic!("expected proper list: {value:?}")
    };
    items
}
fn bytes(value: &Datum) -> &[u8] {
    let Datum::Bytevector(bytes) = value else {
        panic!("expected bytevector: {value:?}")
    };
    bytes
}
fn integer(value: &Datum) -> BigInt {
    let Datum::Number(Number::Exact(n)) = value else {
        panic!("expected exact integer: {value:?}")
    };
    assert!(n.is_integer());
    n.to_integer()
}
fn model(number: &BigInt, size: usize, little: bool) -> Vec<u8> {
    let mut bytes = vec![if number < &BigInt::from(0) { 255 } else { 0 }; size];
    let encoded = number.to_signed_bytes_be();
    let count = size.min(encoded.len());
    bytes[size - count..].copy_from_slice(&encoded[encoded.len() - count..]);
    if little {
        bytes.reverse();
    }
    bytes
}
fn rejected(expressions: &[String]) {
    let program = format!(
        "(list {})",
        expressions
            .iter()
            .map(|source| format!("(guard (c ((assertion-violation? c) #t)) {source} #f)"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    let results = list(value(&program));
    assert_eq!(results.len(), expressions.len());
    for (result, source) in results.iter().zip(expressions) {
        assert_eq!(*result, Datum::Boolean(true), "{source}");
    }
}

#[test]
fn mandatory_endianness_uses_scheme_truth_and_optional_bom_detection() {
    for width in [16, 32] {
        let data = if width == 16 {
            "#vu8(254 255 0 65)"
        } else {
            "#vu8(0 0 254 255 0 0 0 65)"
        };
        for flag in [
            "#t",
            "'mandatory",
            "0",
            "'()",
            "\"\"",
            "(vector)",
            "(lambda () #f)",
        ] {
            eval(
                &format!(
                    "(map char->integer (string->list (utf{width}->string {data} (endianness big) {flag})))"
                ),
                "(65279 65)",
            );
        }
        for flag in ["", " #f"] {
            eval(
                &format!(
                    "(map char->integer (string->list (utf{width}->string {data} (endianness little){flag})))"
                ),
                "(65)",
            );
        }
    }
}

#[test]
fn every_signed_fill_returns_mutable_independent_bytes() {
    let mut vm = Vm::default();
    for fill in -128..=255 {
        let result = vm
            .eval(&format!("{IMPORT}(make-bytevector 2 {fill})"))
            .unwrap();
        assert!(vm.value_is_mutable(&result.objects[0]).unwrap());
        assert_eq!(
            vm.export_value(&result.objects[0]).unwrap(),
            Datum::Bytevector(vec![fill as u8; 2])
        );
    }
}

#[test]
fn all_integer_fields_match_independent_twos_complement_arrays() {
    let mut program = String::from("(list ");
    let mut expected = Vec::new();
    for size in [1usize, 2, 3, 4, 8, 16, 32] {
        for signed in [false, true] {
            for little in [false, true] {
                let bits = size * 8;
                let lower = if signed {
                    -(BigInt::one() << (bits - 1))
                } else {
                    BigInt::from(0)
                };
                let upper: BigInt = (BigInt::one() << (bits - usize::from(signed))) - 1;
                let numbers = [
                    lower,
                    upper.clone(),
                    BigInt::from(0),
                    BigInt::from(1),
                    &upper >> 1,
                    BigInt::from(if signed { -1 } else { 255 }),
                ];
                for number in numbers {
                    for offset in [0, 1, 5] {
                        let width = if [1, 2, 4, 8].contains(&size) {
                            bits.to_string()
                        } else {
                            "int".into()
                        };
                        let stem = format!("bytevector-{}{width}", if signed { "s" } else { "u" });
                        let suffix = if size == 1 {
                            String::new()
                        } else {
                            format!(
                                " (endianness {}){}",
                                if little { "little" } else { "big" },
                                if [3, 16, 32].contains(&size) {
                                    format!(" {size}")
                                } else {
                                    String::new()
                                }
                            )
                        };
                        program.push_str(&format!("(let ((b (make-bytevector {} 85))) ({stem}-set! b {offset} {number}{suffix}) (list b ({stem}-ref b {offset}{suffix}))) ",size+offset+2));
                        let mut encoded = vec![85; size + offset + 2];
                        encoded[offset..offset + size]
                            .copy_from_slice(&model(&number, size, little));
                        expected.push((encoded, number.clone()));
                    }
                }
            }
        }
    }
    program.push(')');
    let rows = list(value(&program));
    assert_eq!(rows.len(), 504);
    for (i, (row, (encoded, number))) in rows.into_iter().zip(expected).enumerate() {
        let row = list(row);
        assert_eq!(bytes(&row[0]), encoded, "row {i}");
        assert_eq!(integer(&row[1]), number, "row {i}");
    }
}

#[test]
fn native_fields_match_host_order_and_only_native_access_requires_alignment() {
    let little = cfg!(target_endian = "little");
    eval("(native-endianness)", if little { "little" } else { "big" });
    for width in [16usize, 32, 64] {
        for signed in [false, true] {
            let size = width / 8;
            let stem = format!("bytevector-{}{width}", if signed { "s" } else { "u" });
            let number = if signed {
                -(BigInt::one() << (width - 1))
            } else {
                (BigInt::one() << width) - 1
            };
            for offset in [0, size] {
                let row = list(value(&format!(
                    "(let ((b (make-bytevector {}))) ({stem}-native-set! b {offset} {number}) (list ({stem}-native-ref b {offset}) b))",
                    size * 2
                )));
                assert_eq!(integer(&row[0]), number);
                let mut expected = vec![0; size * 2];
                expected[offset..offset + size].copy_from_slice(&model(&number, size, little));
                assert_eq!(bytes(&row[1]), expected);
            }
            rejected(&[
                format!("({stem}-native-ref (make-bytevector 16) 1)"),
                format!("({stem}-native-set! (make-bytevector 16) 1 0)"),
            ]);
            eval(
                &format!(
                    "(let ((b (make-bytevector 16))) ({stem}-set! b 1 42 (endianness big)) ({stem}-ref b 1 (endianness big)))"
                ),
                "42",
            );
        }
    }
}

#[test]
fn generic_lists_preserve_all_wide_numbers_and_orders() {
    for size in [1, 2, 3, 8, 16] {
        for order in ["big", "little"] {
            for signed in [false, true] {
                let kind = if signed { "sint" } else { "uint" };
                let end = (BigInt::one() << (size * 8 - usize::from(signed))) - 1;
                let values = format!("'(0 {} {end})", if signed { -1 } else { 1 });
                eval(
                    &format!(
                        "(equal? {values} (bytevector->{kind}-list ({kind}-list->bytevector {values} (endianness {order}) {size}) (endianness {order}) {size}))"
                    ),
                    "#t",
                );
                eval(
                    &format!(
                        "(list (bytevector-length ({kind}-list->bytevector '() (endianness {order}) {size})) (bytevector->{kind}-list #vu8() (endianness {order}) {size}))"
                    ),
                    "(0 ())",
                );
            }
        }
    }
    eval(
        "(let* ((n (- (expt 2 4096) 3)) (b (make-bytevector 512))) (bytevector-uint-set! b 0 n (endianness little) 512) (and (= n (bytevector-uint-ref b 0 (endianness little) 512)) (= -3 (bytevector-sint-ref b 0 (endianness little) 512))))",
        "#t",
    );
}

#[test]
fn overlapping_copies_match_every_small_array_range() {
    let mut program = String::from("(list ");
    let mut expected = Vec::new();
    for length in 0..=6 {
        for from in 0..=length {
            for to in 0..=length {
                for count in 0..=(length - from).min(length - to) {
                    let mut data = (1..=length as u8).collect::<Vec<_>>();
                    let literal = Datum::Bytevector(data.clone()).write();
                    data.copy_within(from..from + count, to);
                    expected.push(data);
                    program.push_str(&format!("(let ((b (bytevector-copy {literal}))) (bytevector-copy! b {from} b {to} {count}) b) "));
                }
            }
        }
    }
    program.push(')');
    let rows = list(value(&program));
    assert_eq!(rows.len(), expected.len());
    for (index, (actual, expected)) in rows.iter().zip(expected).enumerate() {
        assert_eq!(bytes(actual), expected, "copy row {index}");
    }
}

#[test]
fn ieee_fields_match_host_byte_buffers_and_exact_float_bits() {
    for width in [32, 64] {
        for order in ["big", "little", "native"] {
            for number in [
                0.0,
                -0.0,
                1.5,
                -3.25,
                f64::from_bits(1),
                f64::MIN_POSITIVE,
                f64::MAX,
                f32::from_bits(1) as f64,
                f32::MIN_POSITIVE as f64,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NAN,
            ] {
                let size = width / 8;
                let offset = if order == "native" { size } else { 1 };
                let stem = format!(
                    "bytevector-ieee-{}{}",
                    if width == 32 { "single" } else { "double" },
                    if order == "native" { "-native" } else { "" }
                );
                let suffix = if order == "native" {
                    String::new()
                } else {
                    format!(" (endianness {order})")
                };
                let literal = if number.is_nan() {
                    "+nan.0".into()
                } else if number == f64::INFINITY {
                    "+inf.0".into()
                } else if number == f64::NEG_INFINITY {
                    "-inf.0".into()
                } else {
                    format!("{number:?}")
                };
                let row = list(value(&format!(
                    "(let ((b (make-bytevector {}))) ({stem}-set! b {offset} {literal}{suffix}) (list b ({stem}-ref b {offset}{suffix})))",
                    offset + size
                )));
                let Datum::Number(Number::Inexact(actual)) = row[1] else {
                    panic!("expected inexact real")
                };
                if number.is_nan() {
                    assert!(actual.is_nan());
                    continue;
                }
                let expected = if width == 32 {
                    (number as f32) as f64
                } else {
                    number
                };
                assert_eq!(actual.to_bits(), expected.to_bits(), "{stem} {literal}");
                let little =
                    order == "little" || order == "native" && cfg!(target_endian = "little");
                let encoded = if width == 32 {
                    if little {
                        (number as f32).to_le_bytes().to_vec()
                    } else {
                        (number as f32).to_be_bytes().to_vec()
                    }
                } else if little {
                    number.to_le_bytes().to_vec()
                } else {
                    number.to_be_bytes().to_vec()
                };
                let mut expected = vec![0; offset + size];
                expected[offset..].copy_from_slice(&encoded);
                assert_eq!(bytes(&row[0]), expected, "{stem} {literal}");
            }
        }
    }
}

#[test]
fn unicode_encoding_matches_host_utf8_utf16_and_scalar_words() {
    let text = "A\0\u{feff}\u{1f600}\u{10ffff}";
    let literal = Datum::String(text.into()).write();
    assert_eq!(
        bytes(&value(&format!("(string->utf8 {literal})"))),
        text.as_bytes()
    );
    for little in [false, true] {
        let order = if little { "little" } else { "big" };
        let utf16 = text
            .encode_utf16()
            .flat_map(|unit| {
                if little {
                    unit.to_le_bytes()
                } else {
                    unit.to_be_bytes()
                }
            })
            .collect::<Vec<_>>();
        let utf32 = text
            .chars()
            .flat_map(|cp| {
                if little {
                    (cp as u32).to_le_bytes()
                } else {
                    (cp as u32).to_be_bytes()
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(
            bytes(&value(&format!(
                "(string->utf16 {literal} (endianness {order}))"
            ))),
            utf16
        );
        assert_eq!(
            bytes(&value(&format!(
                "(string->utf32 {literal} (endianness {order}))"
            ))),
            utf32
        );
    }
}

#[test]
fn invalid_domains_and_immutable_mutations_are_assertions() {
    let mut invalid = [
        "(make-bytevector -1)",
        "(make-bytevector 1.0)",
        "(make-bytevector 1 -129)",
        "(make-bytevector 1 256)",
        "(make-bytevector 1 0.0)",
        "(bytevector-length #f)",
        "(bytevector=? #vu8() #f)",
        "(bytevector-copy #f)",
        "(bytevector-fill! (make-bytevector 2) -129)",
        "(bytevector-copy! #vu8(1) 0 (make-bytevector 1) 0 2)",
        "(bytevector-copy! #vu8(1) 0 (make-bytevector 1) 2 0)",
        "(u8-list->bytevector '(1 . 2))",
        "(u8-list->bytevector '(1 -1))",
        "(u8-list->bytevector '(256))",
        "(u8-list->bytevector '(1.0))",
    ]
    .map(String::from)
    .to_vec();
    for kind in ["u", "s"] {
        for width in [8usize, 16, 32, 64] {
            let size = width / 8;
            let stem = format!("bytevector-{kind}{width}");
            let suffix = if width == 8 { "" } else { " (endianness big)" };
            let below: BigInt = if kind == "u" {
                BigInt::from(-1)
            } else {
                -(BigInt::one() << (width - 1)) - 1
            };
            let above = BigInt::one() << if kind == "u" { width } else { width - 1 };
            for arg in [
                "#f".into(),
                "0.0".into(),
                below.to_string(),
                above.to_string(),
            ] {
                invalid.push(format!("({stem}-set! (make-bytevector 8) 0 {arg}{suffix})"));
            }
            for offset in ["-1", "0.0", "8", "#f"] {
                invalid.push(format!("({stem}-ref (make-bytevector 8) {offset}{suffix})"));
            }
            invalid.push(format!(
                "({stem}-ref (make-bytevector {}) 0{suffix})",
                size - 1
            ));
        }
    }
    for kind in ["uint", "sint"] {
        invalid.push(format!("(bytevector-{kind}-ref #vu8(1 2) 0 'wrong 1)"));
        for size in ["0", "-1", "1.0", "#f"] {
            invalid.push(format!(
                "(bytevector-{kind}-ref #vu8(1 2) 0 (endianness big) {size})"
            ));
        }
        invalid.push(format!(
            "(bytevector->{kind}-list #vu8(1 2 3) (endianness big) 2)"
        ));
        invalid.push(format!(
            "({kind}-list->bytevector '(1 . 2) (endianness big) 2)"
        ));
    }
    for proc in [
        "string->utf8",
        "string->utf16",
        "string->utf32",
        "utf8->string",
    ] {
        invalid.push(format!("({proc} #f)"));
    }
    for width in [16, 32] {
        for endian in ["#f", "'middle", "0"] {
            invalid.push(format!("(utf{width}->string #vu8() {endian})"));
        }
    }
    rejected(&invalid);
    rejected(
        &[
            "(bytevector-u8-set! #vu8(0) 0 1)",
            "(bytevector-fill! #vu8(0) 1)",
            "(bytevector-copy! #vu8(1) 0 #vu8(0) 0 1)",
        ]
        .map(String::from),
    );
}

#[test]
fn all_sixty_standard_arities_are_checked_before_domains() {
    let mut rows = vec![
        ("native-endianness".into(), 0, 0),
        ("bytevector?".into(), 1, 1),
        ("make-bytevector".into(), 1, 2),
        ("bytevector=?".into(), 2, 2),
        ("bytevector-fill!".into(), 2, 2),
        ("bytevector-copy!".into(), 5, 5),
    ];
    for name in [
        "bytevector-length",
        "bytevector-copy",
        "bytevector->u8-list",
        "u8-list->bytevector",
        "string->utf8",
        "utf8->string",
    ] {
        rows.push((name.into(), 1, 1));
    }
    for kind in ["u", "s"] {
        for width in [8, 16, 32, 64] {
            for native in [false, true] {
                if width == 8 && native {
                    continue;
                }
                let stem = format!(
                    "bytevector-{kind}{width}{}",
                    if native { "-native" } else { "" }
                );
                let n = if width == 8 || native { 2 } else { 3 };
                rows.push((format!("{stem}-ref"), n, n));
                rows.push((format!("{stem}-set!"), n + 1, n + 1));
            }
        }
    }
    for kind in ["uint", "sint"] {
        rows.extend([
            (format!("bytevector-{kind}-ref"), 4, 4),
            (format!("bytevector-{kind}-set!"), 5, 5),
            (format!("bytevector->{kind}-list"), 3, 3),
            (format!("{kind}-list->bytevector"), 3, 3),
        ]);
    }
    for kind in ["single", "double"] {
        for native in [false, true] {
            let stem = format!(
                "bytevector-ieee-{kind}{}",
                if native { "-native" } else { "" }
            );
            let n = if native { 2 } else { 3 };
            rows.push((format!("{stem}-ref"), n, n));
            rows.push((format!("{stem}-set!"), n + 1, n + 1));
        }
    }
    for width in [16, 32] {
        rows.push((format!("string->utf{width}"), 1, 2));
        rows.push((format!("utf{width}->string"), 2, 3));
    }
    assert_eq!(rows.len(), 60);
    let mut invalid = Vec::new();
    for (name, min, max) in rows {
        if min > 0 {
            invalid.push(format!(
                "(apply {name} '( {}))",
                vec!["#f"; min - 1].join(" ")
            ));
        }
        invalid.push(format!(
            "(apply {name} '( {}))",
            vec!["#f"; max + 1].join(" ")
        ));
    }
    rejected(&invalid);
}

#[test]
fn invalid_ieee_domains_leave_storage_unchanged() {
    let mut invalid = Vec::new();
    for kind in ["single", "double"] {
        for native in [false, true] {
            let count = if kind == "single" { 4 } else { 8 };
            let stem = format!(
                "bytevector-ieee-{kind}{}",
                if native { "-native" } else { "" }
            );
            let suffix = if native { "" } else { " (endianness big)" };
            for offset in ["-1", "0.0", "#f", "16"] {
                invalid.push(format!(
                    "({stem}-ref (make-bytevector 16) {offset}{suffix})"
                ));
                invalid.push(format!(
                    "({stem}-set! (make-bytevector 16) {offset} 1.0{suffix})"
                ));
            }
            for number in ["#f", "'a", "\"1\"", "1+2i"] {
                invalid.push(format!(
                    "({stem}-set! (make-bytevector 16) 0 {number}{suffix})"
                ));
            }
            invalid.push(format!(
                "({stem}-ref (make-bytevector {}) 0{suffix})",
                count - 1
            ));
            invalid.push(format!(
                "({stem}-set! (make-bytevector {}) 0 1.0{suffix})",
                count - 1
            ));
            if native {
                invalid.extend([
                    format!("({stem}-ref (make-bytevector 16) 1)"),
                    format!("({stem}-set! (make-bytevector 16) 1 1.0)"),
                ]);
            } else {
                invalid.extend([
                    format!("({stem}-ref (make-bytevector 16) 0 'wrong)"),
                    format!("({stem}-set! (make-bytevector 16) 0 1.0 'wrong)"),
                ]);
            }
            eval(
                &format!(
                    "(let ((b (make-bytevector 16 85))) (guard (c ((assertion-violation? c) #t)) ({stem}-set! b 0 #f{suffix})) (bytevector=? b (make-bytevector 16 85)))"
                ),
                "#t",
            );
        }
    }
    rejected(&invalid);
}

#[test]
fn encoding_results_are_independent_mutable_and_bom_orders_are_respected() {
    for width in [8, 16, 32] {
        let suffix = if width == 8 { "" } else { " (endianness big)" };
        eval(
            &format!(
                "(let* ((a (string->utf{width} \"A\")) (b (string->utf{width} \"A\")) (s (utf{width}->string a{suffix})) (t (utf{width}->string a{suffix}))) (bytevector-u8-set! a 0 66) (string-set! s 0 #\\B) (list (not (eq? a b)) (not (eq? s t)) (char->integer (string-ref t 0)) (char->integer (string-ref s 0))))"
            ),
            "(#t #t 65 66)",
        );
    }
    for width in [16, 32] {
        for order in ["big", "little"] {
            let data = match (width, order) {
                (16, "big") => "#vu8(254 255 0 65)",
                (16, _) => "#vu8(255 254 65 0)",
                (_, "big") => "#vu8(0 0 254 255 0 0 0 65)",
                _ => "#vu8(255 254 0 0 65 0 0 0)",
            };
            let opposite = if order == "big" { "little" } else { "big" };
            eval(
                &format!(
                    "(map char->integer (string->list (utf{width}->string {data} (endianness {opposite}) #f)))"
                ),
                "(65)",
            );
            eval(
                &format!(
                    "(map char->integer (string->list (utf{width}->string {data} (endianness {order}) 'mandatory)))"
                ),
                "(65279 65)",
            );
        }
    }
    rejected(
        &[
            "(string->utf16 \"A\" 'bad)",
            "(string->utf32 \"A\" 'bad)",
            "(utf16->string #f (endianness big))",
            "(utf32->string #f (endianness big))",
        ]
        .map(String::from),
    );
}
