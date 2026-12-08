use parrot_scheme_rust::{Datum, DatumReader, ErrorKind, Limits, Vm};

fn literal(text: &str) -> String {
    Datum::String(text.into()).write()
}
fn port(text: &str, custom: bool) -> String {
    let text = literal(text);
    if !custom {
        return format!("(open-string-input-port {text})");
    }
    format!(
        "(let ((s {text}) (at 0)) (make-custom-textual-input-port \"one-scalar\" (lambda (b start count) (if (or (= count 0) (= at (string-length s))) 0 (begin (string-set! b start (string-ref s at)) (set! at (+ at 1)) 1))) #f #f #f))"
    )
}
fn eval(text: &str) -> String {
    Vm::default()
        .eval(&format!("(import (rnrs) (rnrs mutable-strings)) {text}"))
        .expect(text)
        .values
        .pop()
        .unwrap()
}
fn source(text: &str) -> Datum {
    DatumReader::new("grammar.ss", text, Limits::default())
        .unwrap()
        .read_next()
        .expect(text)
        .unwrap()
        .value
}
fn same(text: &str, expected: &str) {
    assert_eq!(source(text).write(), expected, "source: {text}");
    for custom in [false, true] {
        assert_eq!(
            eval(&format!("(get-datum {})", port(text, custom))),
            expected,
            "custom={custom}: {text}"
        );
    }
}
fn scalar(text: &str, expected: u32) {
    assert_eq!(
        source(text),
        Datum::Character(char::from_u32(expected).unwrap()),
        "{text}"
    );
    for custom in [false, true] {
        assert_eq!(
            eval(&format!(
                "(char->integer (get-datum {}))",
                port(text, custom)
            )),
            expected.to_string(),
            "{text}"
        );
    }
}
fn string(text: &str, expected: &str) {
    assert_eq!(source(text), Datum::String(expected.into()), "{text}");
    for custom in [false, true] {
        assert_eq!(
            eval(&format!(
                "(equal? (get-datum {}) {})",
                port(text, custom),
                literal(expected)
            )),
            "#t",
            "{text}"
        );
    }
}
fn reject(text: &str) {
    let error = DatumReader::new("grammar.ss", text, Limits::default())
        .and_then(|mut r| r.read_all())
        .expect_err(text);
    assert_eq!(error.kind, ErrorKind::Reader, "{text}");
    for custom in [false, true] {
        assert_eq!(
            eval(&format!(
                "(let ((p {})) (guard (c ((lexical-violation? c) (and (i/o-read-error? c) (eq? p (i/o-error-port c))))) (get-datum p) #f))",
                port(text, custom)
            )),
            "#t",
            "{text}"
        );
    }
}

#[test]
fn abbreviation_prefixes_never_terminate_atomic_tokens_or_dots() {
    for prefix in ["name", "1", "#t", "#\\a", "(a ."] {
        for abbreviation in ["'", "`", ",", ",@"] {
            let tail = if prefix.starts_with('(') { ")" } else { "" };
            reject(&format!("{prefix}{abbreviation}x{tail}"));
        }
    }
}
#[test]
fn abbreviation_characters_are_legal_character_data_and_escaped_symbols() {
    for text in ["#\\'", "#\\`", "#\\,", "a\\x27;b", "a\\x60;b", "a\\x2c;b"] {
        let expected = source(text).write();
        for custom in [false, true] {
            assert_eq!(
                eval(&format!("(read {})", port(text, custom))),
                expected,
                "{text}; custom={custom}"
            );
        }
    }
}
#[test]
fn actual_delimiters_and_compound_boundaries_separate_datums() {
    for text in ["1#t", "name(2)", "()'x", "\"s\"'x", "1 'x", "#\\a ,x"] {
        assert_eq!(
            DatumReader::new("adjacent.ss", text, Limits::default())
                .unwrap()
                .read_all()
                .unwrap()
                .len(),
            2,
            "{text}"
        );
        for custom in [false, true] {
            assert_eq!(
                eval(&format!(
                    "(let ((p {})) (let* ((a (read p)) (b (read p))) (eof-object? (read p))))",
                    port(text, custom)
                )),
                "#t",
                "{text}; custom={custom}"
            );
        }
    }
}

#[test]
fn nonfinite_numbers_in_every_radix_and_exactness() {
    for (prefix, radix) in [("#b", 2), ("#o", 8), ("#d", 10), ("#x", 16)] {
        for exactness in ["", "#i"] {
            for number in [
                "+inf.0", "-inf.0", "+nan.0", "-nan.0", "+inf.0i", "1+inf.0i",
            ] {
                let text = format!("{exactness}{prefix}{number}");
                let expected = source(&format!("{exactness}{number}")).write();
                same(&text, &expected);
                assert_eq!(
                    eval(&format!("(string->number {})", literal(&text))),
                    expected
                );
                assert_eq!(
                    eval(&format!("(string->number {} {radix})", literal(number))),
                    expected
                );
            }
        }
        same(&format!("{prefix}+inf.0@0"), "+inf.0");
        reject(&format!("#e{prefix}+inf.0"));
        reject(&format!("{prefix}#e-nan.0"));
    }
    same("#xA+inf.0i", "10.0+inf.0i");
    same("#X+INF.0+Ai", "+inf.0+10.0i");
}
#[test]
fn r6rs_comments_need_no_following_delimiter() {
    for prefix in ["#!r6rs", "#!r6rs#!r6rs", "#|x|##!r6rs"] {
        for (text, expected) in [
            ("42", "42"),
            ("'x", "(quote x)"),
            ("X", "X"),
            ("#t", "#t"),
            ("()", "()"),
        ] {
            same(&format!("{prefix}{text}"), expected);
        }
    }
    same("(a #!r6rs. b)", "(a . b)");
}
#[test]
fn unicode_whitespace_and_all_line_comment_separators() {
    for cp in [
        9, 10, 11, 12, 13, 0x85, 0xa0, 0x1680, 0x2000, 0x200a, 0x2028, 0x2029, 0x202f, 0x205f,
        0x3000,
    ] {
        let space = char::from_u32(cp).unwrap();
        same(&format!("({space}a{space}b{space})"), "(a b)");
    }
    for ending in [
        "\n", "\r", "\r\n", "\u{85}", "\r\u{85}", "\u{2028}", "\u{2029}",
    ] {
        same(&format!("; ignored{ending}42"), "42");
    }
    for comment in ["#| #| nested |# other |#", "#;#;a b", "#;(a . b)", "#!r6rs"] {
        same(&format!("({comment} 42)"), "(42)");
    }
}
#[test]
fn identifiers_preserve_case_and_unicode_categories() {
    for text in [
        "+",
        "-",
        "...",
        "->",
        "->-",
        "->0",
        "lambda",
        "Foo",
        "FOO",
        "a1+-.@",
        "中😀",
        "\u{301}a",
        "\u{e000}",
        "a\u{661}\u{903}\u{20dd}",
    ] {
        assert_eq!(source(text), Datum::Symbol(text.into()));
        for custom in [false, true] {
            assert_eq!(
                eval(&format!(
                    "(symbol->string (get-datum {}))",
                    port(text, custom)
                )),
                literal(text)
            );
        }
    }
    for (text, expected) in [
        ("\\x0;", "\0"),
        ("\\x31;", "1"),
        ("a\\x27;b", "a'b"),
        ("\\x10ffff;", "\u{10ffff}"),
        ("\\x7b;", "{"),
        ("->\\x20;", "-> "),
    ] {
        assert_eq!(source(text), Datum::Symbol(expected.into()));
        for custom in [false, true] {
            assert_eq!(
                eval(&format!(
                    "(symbol->string (get-datum {}))",
                    port(text, custom)
                )),
                literal(expected)
            );
        }
    }
    for text in [
        ".",
        "..",
        "+name",
        "-name",
        "@name",
        "{",
        "}",
        "a|b",
        "\u{661}a",
        "\u{903}a",
        "\u{20dd}a",
        "\\X41;",
        "\\x;",
        "\\xD800;",
        "\\x110000;",
    ] {
        reject(text);
    }
}
#[test]
fn characters_have_case_sensitive_names_and_scalar_boundaries() {
    for (text, expected) in [
        ("#\\nul", 0),
        ("#\\alarm", 7),
        ("#\\backspace", 8),
        ("#\\tab", 9),
        ("#\\linefeed", 10),
        ("#\\newline", 10),
        ("#\\vtab", 11),
        ("#\\page", 12),
        ("#\\return", 13),
        ("#\\esc", 27),
        ("#\\space", 32),
        ("#\\delete", 127),
        ("#\\x00000001", 1),
        ("#\\x10FFFF", 0x10ffff),
        ("#\\😀", 0x1f600),
    ] {
        scalar(text, expected);
    }
    for text in [
        "#\\Alarm",
        "#\\alert",
        "#\\XFF",
        "#\\xD800",
        "#\\xDFFF",
        "#\\x110000",
        "#\\x1z",
        "#\\(x",
        "#\\😀x",
    ] {
        reject(text);
    }
}
#[test]
fn strings_normalize_physical_endings_and_preserve_escapes() {
    for ending in ["\n", "\r", "\r\n", "\u{85}", "\r\u{85}", "\u{2028}"] {
        string(&format!("\"a{ending}b\""), "a\nb");
        string(&format!("\"a\\ \t{ending}\u{2000} b\""), "ab");
    }
    string(
        "\"\\a\\b\\t\\n\\v\\f\\r\\\"\\\\\\x41;\\x1f600;\"",
        "\u{7}\u{8}\t\n\u{b}\u{c}\r\"\\A😀",
    );
    string("\"a\u{2029}b\"", "a\u{2029}b");
    for text in [
        "\"\\X41;\"",
        "\"\\q\"",
        "\"\\x;\"",
        "\"\\xD800;\"",
        "\"\\x110000;\"",
        "\"a\\ b\"",
        "\"a\\\u{2029}b\"",
    ] {
        reject(text);
    }
}
#[test]
fn compound_grammar_and_eight_abbreviations() {
    for (prefix, name) in [
        ("'", "quote"),
        ("`", "quasiquote"),
        (",", "unquote"),
        (",@", "unquote-splicing"),
        ("#'", "syntax"),
        ("#`", "quasisyntax"),
        ("#,", "unsyntax"),
        ("#,@", "unsyntax-splicing"),
    ] {
        same(&format!("{prefix}[a . b]"), &format!("({name} (a . b))"));
    }
    same(
        "[a [b . c] #(d #vu8(#xFF #e1.0 2/1))]",
        "(a (b . c) #(d #vu8(255 1 2)))",
    );
    for text in [
        "[)",
        "(]",
        "[a . b c]",
        "[. a]",
        "#(a . b)",
        "#vu8(1 . 2)",
        "#vu8(256)",
        "#vu8(-1)",
        "#vu8(1.0)",
        "#vu8(#i1)",
        "#VU8(1)",
        "#u8(1)",
        "#true",
        "#false",
        "#1=(a)",
        "|symbol|",
    ] {
        reject(text);
    }
}
#[test]
fn numeric_productions_exactness_radix_exponent_and_complex() {
    for (text, expected) in [
        ("#e#b101/10", "5/2"),
        ("#O#I17", "15.0"),
        ("#D+1", "1"),
        ("#x-f/10", "-15/16"),
        (".5", "0.5"),
        ("1.", "1.0"),
        ("1e+2", "100.0"),
        ("1S-2", "0.01"),
        ("#e1.25L1", "25/2"),
        ("1.5|53", "1.5"),
        ("#x1e+fi", "30+15i"),
        ("#x+fi", "0+15i"),
        ("-i", "0-1i"),
        ("1e+2-3i", "100.0-3.0i"),
    ] {
        same(text, expected);
    }
    for text in [
        "#b2",
        "#o8",
        "#xg",
        "#x1.0",
        "#b1e2",
        "#e#e1",
        "#x#d1",
        "1/0",
        "1/-2",
        "1/+2",
        "1/2/3",
        "1e",
        "1|",
        "1|x",
        "1.0|53|53",
        "1@2@3",
        "1+-2i",
        "2i",
        "#e+inf.0",
        "#e+nan.0",
    ] {
        reject(text);
    }
}

#[test]
fn official_character_table_uses_independent_scalar_values() {
    for (text, expected) in [
        ("#\\a", 97),
        ("#\\A", 65),
        ("#\\(", 40),
        ("#\\ ", 32),
        ("#\\nul", 0),
        ("#\\alarm", 7),
        ("#\\backspace", 8),
        ("#\\tab", 9),
        ("#\\linefeed", 10),
        ("#\\newline", 10),
        ("#\\vtab", 11),
        ("#\\page", 12),
        ("#\\return", 13),
        ("#\\esc", 27),
        ("#\\space", 32),
        ("#\\delete", 127),
        ("#\\xFF", 255),
        ("#\\x03BB", 955),
        ("#\\x00006587", 25991),
        ("#\\λ", 955),
        ("#\\xA", 10),
        ("#\\xff", 255),
        ("#\\x000000001", 1),
        ("#\\x10FFFF", 0x10ffff),
    ] {
        scalar(text, expected);
    }
}
#[test]
fn official_character_rejections_and_following_datums() {
    for text in [
        "#\\x0001z",
        "#\\λx",
        "#\\alarmx",
        "#\\Alarm",
        "#\\alert",
        "#\\(x)",
        "#\\(x",
        "#\\x00110000",
        "#\\xD800",
    ] {
        reject(text);
    }
    for custom in [false, true] {
        for (text, expected) in [
            ("#\\alarm x", "(7 x #t)"),
            ("#\\x ff", "(120 ff #t)"),
            ("#\\x(ff)", "(120 (ff) #t)"),
            ("#\\((x)", "(40 (x) #t)"),
        ] {
            assert_eq!(
                eval(&format!(
                    "(let ((p {})) (list (char->integer (get-datum p)) (get-datum p) (eof-object? (get-datum p))))",
                    port(text, custom)
                )),
                expected
            );
        }
    }
}
#[test]
fn official_string_table_uses_independent_scalar_values() {
    for (text, expected) in [
        ("\"abc\"", "abc"),
        ("\"\\x41;bc\"", "Abc"),
        ("\"\\x41; bc\"", "A bc"),
        ("\"\\x41bc;\"", "\u{41bc}"),
        ("\"\\x00000041;\"", "A"),
        ("\"\\x0010FFFF;\"", "\u{10ffff}"),
        ("\"\\x000000001;\"", "\u{1}"),
        ("\"A\nbc\"", "A\nbc"),
        ("\"λ\"", "λ"),
        ("\"\\x03bb;\"", "λ"),
        (
            "\"\\a\\b\\t\\n\\v\\f\\r\\\"\\\\\"",
            "\u{7}\u{8}\t\n\u{b}\u{c}\r\"\\",
        ),
    ] {
        string(text, expected);
    }
}
#[test]
fn official_string_rejections_keep_lexical_and_port_conditions() {
    for text in [
        "\"\\x41\"",
        "\"\\x;\"",
        "\"\\x41bx;\"",
        "\"\\x00110000;\"",
        "\"\\xD800;\"",
        "\"\\A\"",
        "\"\\X41;\"",
        "\"\\q\"",
        "\"unfinished",
    ] {
        reject(text);
    }
}
#[test]
fn official_booleans_and_escaped_identifiers() {
    for (text, expected) in [
        ("#t", "#t"),
        ("#T", "#t"),
        ("#f", "#f"),
        ("#F", "#f"),
        ("H\\x65;llo", "Hello"),
        ("\\x3BB;", "λ"),
    ] {
        same(text, expected);
    }
    for text in ["#true", "#false", "#t0", "#Fz", "{", "}", "|x|", "#1=(a)"] {
        reject(text);
    }
    for custom in [false, true] {
        assert_eq!(
            eval(&format!(
                "(let ((p {})) (eq? (get-datum p) (get-datum p)))",
                port("Foo FOO", custom)
            )),
            "#f"
        );
    }
}
#[test]
fn official_datum_examples_and_matching_delimiters() {
    for (text, expected) in [
        ("(4 . 5)", "(4 . 5)"),
        ("(+ 2 6)", "(+ 2 6)"),
        ("(a . (b . (c . (d . (e . ())))))", "(a b c d e)"),
        ("[]", "()"),
        ("[a b . [c d]]", "(a b c d)"),
        ("#(0 (2 2 2 2) \"Anna\")", "#(0 (2 2 2 2) \"Anna\")"),
        ("#vu8(2 24 123)", "#vu8(2 24 123)"),
        ("#vu8()", "#vu8()"),
        ("#()", "#()"),
    ] {
        same(text, expected);
    }
    for text in [
        "[a)",
        "(a]",
        "(. a)",
        "(a .)",
        "(a . b c)",
        "#(a . b)",
        "#vu8(1 . 2)",
        "#vu8(1.0)",
        "#vu8(1/2)",
        "#vu8(256)",
        "#vu8(-1)",
        "#vu8(a)",
    ] {
        reject(text);
    }
}
#[test]
fn official_comments_require_datums_and_abbreviations_require_operands() {
    for (text, expected) in [
        ("#;#;a b 42", "42"),
        ("#| ;\" #| nested |# text |#42", "42"),
        ("#!r6rs42", "42"),
        ("(#;(+ 2 6) 7)", "(7)"),
    ] {
        same(text, expected);
    }
    for text in [
        "#;",
        "#;#;a",
        "#;(a .)",
        "#|",
        "#|#||#",
        "'",
        "`",
        ",",
        ",@",
        "#'",
        "#`",
        "#,",
        "#,@",
        "(')",
        "(#;)",
        "#;(bad . tail extra)",
    ] {
        reject(text);
    }
    for custom in [false, true] {
        for text in ["", "; eof", "#;42", "#!r6rs", "#|done|#", "#;#;a b"] {
            assert_eq!(
                eval(&format!("(eof-object? (get-datum {}))", port(text, custom))),
                "#t"
            );
        }
    }
}

fn mantissa(text: &str, expected: &str) {
    same(text, expected);
    assert_eq!(
        eval(&format!("(string->number {})", literal(text))),
        expected,
        "{text}"
    );
}
#[test]
fn requested_mantissa_bits_round_to_even_midpoints() {
    for (text, expected) in [
        ("1.1|1", "1.0"),
        ("1.1|2", "1.0"),
        ("1.25|2", "1.0"),
        ("1.75|2", "2.0"),
        ("7|2", "8.0"),
        ("3|2", "3.0"),
        ("0.75|1", "1.0"),
        ("-1.25|2", "-1.0"),
        ("-1.75|2", "-2.0"),
        ("#i1.1|1", "1.0"),
        ("1.1S0|2", "1.0"),
    ] {
        mantissa(text, expected);
    }
}
#[test]
fn decimal_mantissa_input_is_not_prerounded_to_double() {
    for (text, expected) in [
        ("1.25000000000000001|2", "1.5"),
        ("1.24999999999999999|2", "1.0"),
        ("-1.25000000000000001|2", "-1.5"),
        ("-1.24999999999999999|2", "-1.0"),
    ] {
        mantissa(text, expected);
    }
}
#[test]
fn exact_prefix_uses_rounded_binary_value() {
    for (text, expected) in [
        ("#e1.1|1", "1"),
        ("#e1.1|2", "1"),
        ("#e1.1|53", "2476979795053773/2251799813685248"),
        ("#e1.1|54", "9907919180215091/9007199254740992"),
        ("#e1.25000000000000001|2", "3/2"),
        ("#e1.1", "11/10"),
    ] {
        mantissa(text, expected);
    }
}
#[test]
fn mantissa_zero_width_and_underflow_keep_signed_zero() {
    for (text, expected) in [
        ("1.0|0", "0.0"),
        ("-1.0|0", "-0.0"),
        ("-0.0|1", "-0.0"),
        ("#e1.1|0", "0"),
        ("3e-324|1", "0.0"),
        ("-3e-324|1", "-0.0"),
        ("1e999999|0", "0.0"),
    ] {
        mantissa(text, expected);
    }
}
#[test]
fn exact_mantissa_rounding_avoids_double_overflow_and_underflow() {
    let scale = (num_bigint::BigInt::from(1) << 1329usize).to_string();
    mantissa("#e1e400|1", &scale);
    mantissa("#e1e-400|1", &format!("1/{scale}"));
    mantissa("#e-1e-400|1", &format!("-1/{scale}"));
    mantissa("#e1.5|1000", "3/2");
}
#[test]
fn mantissa_exponent_extremes_and_large_available_precision() {
    mantissa("1e308|1", "8.98846567431158E307");
    for (text, expected) in [
        ("1e999999|1", "+inf.0"),
        ("-1e-999999|1", "-0.0"),
        ("1.1|54", "1.1"),
        ("1.1|1000", "1.1"),
    ] {
        mantissa(text, expected);
    }
}
#[test]
fn complex_components_each_honor_width_and_share_exactness() {
    for (text, expected) in [
        ("1.1|1+1.75|2i", "1.0+2.0i"),
        ("#e1.1|1+1.75|2i", "1+2i"),
        ("#e+1.1|2i", "0+1i"),
        ("1.5|2+0.0|0i", "1.5+0.0i"),
    ] {
        mantissa(text, expected);
    }
}
#[test]
fn mantissa_width_and_exact_exponent_restrictions() {
    for text in ["#e1.1|18446744073709551616", "#e1e3000000000|1"] {
        assert_eq!(
            DatumReader::new("mantissa-limit.ss", text, Limits::default())
                .and_then(|mut r| r.read_all())
                .expect_err(text)
                .kind,
            ErrorKind::Restriction
        );
    }
}
