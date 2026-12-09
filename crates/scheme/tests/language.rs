use parrot_scheme_rust::{Datum, ErrorKind, Limits, Number, RunState, Vm, read};

fn result(source: &str) -> Vec<String> {
    Vm::default().eval(source).unwrap().values
}

#[test]
fn case_clause_diagnostics_use_the_offending_datum_and_validate_structure_first() {
    let improper = "Expected proper syntax list";
    let cases = [
        ("(case)", 1, "case requires a key and at least one clause"),
        (
            "(case (values 1 2))",
            1,
            "case requires a key and at least one clause",
        ),
        ("(case 0 ())", 9, "Empty case clause"),
        ("(case 0 ((1)))", 9, "case clause needs a body"),
        ("(case 0 (foo))", 10, improper),
        ("(case 0 (1 2))", 10, improper),
        ("(case 3 #f)", 9, improper),
        ("(case 0 ((a . b) 1))", 10, improper),
        ("(case (if) (bad 0))", 13, improper),
        ("(case 0 ((0) (if)) (bad 1))", 21, improper),
        (
            "(case 0 (else 1) ((a) 2))",
            1,
            "else must be last and have a body",
        ),
        (
            "(let-syntax ((m (syntax-rules () ((_ x) (case 0 (x 1)))))) (m foo))",
            63,
            improper,
        ),
        ("(case (if) ((0) (if)))", 17, "if expects 2 or 3 operands"),
        (
            "(case (if) (else 1) ((0) 0))",
            1,
            "else must be last and have a body",
        ),
    ];
    for (program, column, message) in cases {
        let source = format!("(import (rnrs))\n{program}\n");
        let error = Vm::default().eval_named("check.ss", &source).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Compile, "{program}");
        assert_eq!(error.message, message, "{program}");
        let span = error.span.unwrap();
        assert_eq!((span.line, span.column), (2, column), "{program}");
    }
}

#[test]
fn case_demands_one_key_value_for_valid_clauses() {
    for (expression, count) in [
        ("(case (values 1 2) (() 7))", 2),
        ("(case (values) (else 1))", 0),
        ("(case (values 1 2) ((1) 2))", 2),
    ] {
        let source = format!("(import (rnrs))\n{expression}");
        let error = Vm::default().eval_named("check.ss", &source).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Values);
        assert_eq!(error.message, format!("Expected one value, got {count}"));
        let span = error.span.unwrap();
        assert_eq!((span.line, span.column), (2, 1));
    }
    assert_eq!(
        result("(call-with-values (lambda () (case 0 (else (values 1 2)))) list)"),
        ["(1 2)"]
    );
}

#[test]
fn macro_remainder_keeps_proper_improper_and_empty_tails_across_repeated_output() {
    let source = "(import (rnrs))
        (define-syntax tails
          (syntax-rules ()
            ((_ (head . rest) ...) (quote ((rest rest) ...)))))
        (tails (a b c) (a b . end) (a . end) (a))";
    assert_eq!(
        result(source),
        ["(((b c) (b c)) ((b . end) (b . end)) (end end) (() ()))"]
    );
}

#[test]
fn cons_star_handles_long_apply_without_changing_the_argument_list() {
    assert_eq!(
        result(include_str!("fixtures/cons_star/long-apply.ss")),
        ["#t"]
    );
}

#[test]
fn equal_compares_different_periods_and_observes_mutations_across_calls() {
    assert_eq!(
        result(include_str!("fixtures/equality/different-periods.ss")),
        ["(#t #f #t found)"]
    );
}

#[test]
fn oversized_port_count_stops_at_first_callback_eof() {
    assert_eq!(
        result(include_str!("fixtures/port_count/callback-eof.ss")),
        ["#t"]
    );
}

#[test]
fn actual_port_result_limit_retains_next_byte_for_the_caller() {
    assert_eq!(
        result(include_str!("fixtures/port_count/overflow.ss")),
        ["#t"]
    );
}

#[test]
fn requesting_exactly_the_port_limit_does_not_look_ahead() {
    assert_eq!(result(include_str!("fixtures/port_count/exact.ss")), ["#t"]);
}

#[test]
fn vm_budget_rejection_leaves_the_hashtable_entry_available() {
    let mut vm = Vm::new(Limits {
        resources: parrot_scheme_rust::ResourceLimits {
            allocation_bytes: 512 * 1024,
            source_bytes: 65536,
            snapshot_bytes: 65536,
            ..Default::default()
        },
        ..Default::default()
    })
    .unwrap();
    vm.enable_interaction().unwrap();
    vm.eval("(define h (make-eq-hashtable)) (hashtable-set! h 'key 42)")
        .unwrap();
    assert_eq!(
        vm.eval("(hashtable-clear! h 1048576)").unwrap_err().kind,
        ErrorKind::Resource
    );
    assert_eq!(
        vm.eval("(list (hashtable-size h) (hashtable-ref h 'key #f))")
            .unwrap()
            .values,
        ["(1 42)"]
    );
}

#[test]
fn independent_environments_do_not_exhaust_later_imports_or_declarations() {
    let mut vm = Vm::default();
    vm.add_library_source_named(
        "one.sls",
        "(library (lifetime one) (export answer) (import (rnrs base)) (define answer 42))",
    )
    .unwrap();
    vm.enable_interaction().unwrap();
    let source = "(let loop ((n 10001)) (let ((e (environment '(lifetime one))))
        (if (= n 1) (eval 'answer e) (loop (- n 1)))))";
    assert_eq!(vm.eval(source).unwrap().values, ["42"]);
    vm.eval("(library (lifetime two) (export answer) (import (lifetime one)))")
        .unwrap();
    assert_eq!(
        vm.eval("(import (lifetime two)) answer").unwrap().values,
        ["42"]
    );
}

#[test]
fn transitive_libraries_and_the_program_have_separate_macro_expansion_limits() {
    let transformer = "(define-syntax m (syntax-rules () ((_) 1)))";
    let mut vm = Vm::default();
    vm.add_library_source(&format!(
        "(library (first) (export) (import (rnrs)) {transformer} {})",
        "(m) ".repeat(4096)
    ))
    .unwrap();
    vm.add_library_source(&format!(
        "(library (second) (export) (import (rnrs) (first)) {transformer} (m))"
    ))
    .unwrap();
    let evaluate = |vm: &mut Vm, count| {
        vm.eval(&format!(
            "(import (rnrs) (second)) {transformer} {} 42",
            "(m) ".repeat(count)
        ))
    };
    assert_eq!(evaluate(&mut vm, 1).unwrap().values, ["42"]);
    let error = evaluate(&mut vm, 4097).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Restriction);
    assert_eq!(error.message, "Macro expansion limit exceeded");
}

#[test]
fn transitive_imports_share_one_limit_and_failure_allows_independent_retry() {
    let mut vm = Vm::default();
    vm.add_library_source_named("leaf", "(library (leaf) (export) (import))")
        .unwrap();
    let leaves = "(leaf) ".repeat(5000);
    for name in ["first", "second"] {
        vm.add_library_source_named(
            name,
            &format!("(library ({name}) (export) (import {leaves}))"),
        )
        .unwrap();
    }
    vm.enable_interaction().unwrap();
    let error = vm.eval("(import (first) (second))").unwrap_err();
    assert_eq!(error.kind, ErrorKind::Restriction);
    assert!(error.message.contains("Library resolution work limit"));
    assert_eq!(vm.eval("(import (second)) 42").unwrap().values, ["42"]);
}

#[test]
fn wrapped_for_library_supports_value_and_macro_imports_at_run_level() {
    let source = "(library (for helpers) (export n get-n) (import (rnrs))
        (define n 42) (define-syntax get-n (syntax-rules () ((_) n))))
        (import (rnrs) (rnrs eval) (for (prefix (library (for helpers)) x:) run))
        (let ((e (environment '(library (for helpers)))))
          (list x:n (x:get-n) (eval 'n e) (eval '(get-n) e)))";
    assert_eq!(result(source), ["(42 42 42 42)"]);
}

#[test]
fn implicit_for_library_is_rejected_in_every_nested_import_set_position() {
    let library = "(library (for helpers) (export n) (import (rnrs)) (define n 42))";
    for spec in [
        "(prefix (for helpers) x:)",
        "(only (for helpers) n)",
        "(except (for helpers) n)",
        "(rename (for helpers) (n x))",
        "(for (for helpers) run)",
    ] {
        let program = format!("{library} (import (rnrs) {spec}) 1");
        assert_eq!(
            Vm::default().eval(&program).unwrap_err().kind,
            ErrorKind::Library,
            "{spec}"
        );
        let program = format!(
            "{library} (import (rnrs) (rnrs eval))
            (guard (c (else (assertion-violation? c))) (environment '{spec}) #f)"
        );
        assert_eq!(result(&program), ["#t"], "{spec}");
    }
}

#[test]
fn long_proper_list_has_exact_length_without_materializing_its_elements() {
    let mut vm = Vm::new(Limits {
        heap_objects: 1_100_000,
        heap_bytes: 512 << 20,
        ..Limits::default()
    })
    .unwrap();
    let source = "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings))
        (let ((xs (cons 'a (cons 'b (vector->list (make-vector 1048575 #f))))))
          (list (list? xs) (length xs)))";
    assert_eq!(vm.eval(source).unwrap().values, ["(#t 1048577)"]);
}

#[test]
fn list_shape_tracks_changes_to_the_tail_and_ignores_cycles_through_car() {
    let source = "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings))
        (define xs (list 1 2 3 4 5)) (define last (list-tail xs 4)) (set-car! xs xs)
        (define (shape x) (list (list? x) (guard (c ((assertion-violation? c) 'bad)) (length x))))
        (let* ((empty (shape '())) (proper (shape xs))
               (cycle (begin (set-cdr! last (cdr xs)) (shape xs)))
               (dotted (begin (set-cdr! last 'end) (shape xs))))
          (set-cdr! last '()) (list empty proper cycle dotted (shape xs)))";
    assert_eq!(result(source), ["((#t 0) (#t 5) (#f bad) (#f bad) (#t 5))"]);
}

#[test]
fn wide_signed_fields_preserve_the_source_and_destination_after_a_rejected_write() {
    check(
        "(let* ((width 129) (unit (expt 2 1031)) (lo (- unit)) (hi (- unit 1))
                (big (endianness big)) (little (endianness little))
                (bytes (sint-list->bytevector (list lo hi) little width)))
           (bytevector-sint-set! bytes width hi big width)
           (let ((rejected (guard (c ((assertion-violation? c) #t))
                             (bytevector-sint-set! bytes 0 unit big width) #f)))
             (and rejected (= (bytevector-sint-ref bytes 0 little width) lo)
                  (= (bytevector-sint-ref bytes width big width) hi)
                  (= (bytevector-u8-ref bytes 128) 128)
                  (= (bytevector-u8-ref bytes width) 127)
                  (= (+ hi 1) unit))))",
        "#t",
    );
}

#[test]
fn string_append_limit_counts_scalars_independently_of_utf16_width() {
    check(
        r#"(let* ((wide (make-string 524288 #\x1F600))
                  (joined (string-append wide "" wide)))
             (string-set! joined 0 #\a)
             (and (= (string-length joined) 1048576)
                  (char=? (string-ref wide 0) #\x1F600)
                  (char=? (string-ref joined 1048575) #\x1F600)
                  (guard (c ((implementation-restriction-violation? c) #t))
                    (string-append joined "a") #f)))"#,
        "#t",
    );
}

#[test]
fn ieee_single_setters_preserve_the_correct_side_of_an_exact_midpoint() {
    check(
        "(let ((b (make-bytevector 8)) (x (+ 1 (expt 2 -24) (expt 2 -94))))
           (bytevector-ieee-single-set! b 1 x (endianness big))
           (let ((big (bytevector-u32-ref b 1 (endianness big))))
             (bytevector-ieee-single-set! b 1 (- x) (endianness little))
             (let ((little (bytevector-u32-ref b 1 (endianness little))))
               (bytevector-ieee-single-native-set! b 4 x)
               (list big little (bytevector-u32-native-ref b 4)))))",
        "(1065353217 3212836865 1065353217)",
    );
}
#[test]
fn encoded_bytevectors_allow_access_through_their_actual_last_byte() {
    check(
        r"(let ((b (string->utf8 (make-string 350000 #\x20ac))))
              (let ((first (bytevector-u8-ref b 1048576)))
                (bytevector-u8-set! b 1049999 255)
                (bytevector-copy! b 1049999 b 1048576 1)
                (list (bytevector-length b) first
                      (bytevector-u8-ref b 1048576) (bytevector-u8-ref b 1049999))))",
        "(1050000 130 255 255)",
    );
}

#[test]
fn empty_integer_lists_accept_any_positive_field_width() {
    for width in ["8193", "1048576", "(expt 2 64)"] {
        check(
            &format!(
                "(let ((w {width}) (bo 'big))
            (list (bytevector-length (uint-list->bytevector '() bo w))
                  (bytevector->sint-list #vu8() bo w)))"
            ),
            "(0 ())",
        );
    }
    for body in [
        "(uint-list->bytevector '() 'big -1)",
        "(uint-list->bytevector '() 'big 0)",
        "(bytevector-uint-ref (make-bytevector 8193) 1 'little 8193)",
        "(bytevector->sint-list #vu8(0) 'little (expt 2 64))",
    ] {
        check(
            &format!("(guard (c ((assertion-violation? c) 'caught)) {body})"),
            "caught",
        );
    }
}

#[test]
fn wide_fields_bound_significant_bits_in_both_byte_orders() {
    for (order, top) in [("big", 0), ("little", 8192)] {
        check(
            &format!(
                "(define b (make-bytevector 8193 255))
            (bytevector-u8-set! b {top} 0)
            (let ((maximum (bytevector-uint-ref b 0 '{order} 8193)))
              (bytevector-fill! b 0) (bytevector-u8-set! b {top} 255)
              (let ((minimum (bytevector-sint-ref b 0 '{order} 8193)))
                (bytevector-sint-set! b 0 minimum '{order} 8193)
                (list (bitwise-length maximum) (= minimum (bitwise-not maximum))
                      (= minimum (bytevector-sint-ref b 0 '{order} 8193))
                      (bitwise-length (bytevector-uint-ref b 0 '{order} 8193))
                      (begin (bytevector-u8-set! b {top} 254)
                             (bitwise-length (bytevector-sint-ref b 0 '{order} 8193))))))"
            ),
            "(65536 #t #t 65544 65537)",
        );
    }
}

fn check(source: &str, expected: &str) {
    assert_eq!(result(source), vec![expected], "{source}");
}
fn error(source: &str, kind: ErrorKind) {
    assert_eq!(
        Vm::default().eval(source).unwrap_err().kind,
        kind,
        "{source}"
    );
}

#[test]
fn octet_and_character_conversion_errors_keep_kind_message_and_call_site() {
    let mut vm = Vm::default();
    for (expr, kind, detail) in [
        (
            "(u8-list->bytevector '(-1))",
            ErrorKind::Assertion,
            "Expected octet",
        ),
        (
            "(u8-list->bytevector '(256))",
            ErrorKind::Assertion,
            "Expected octet",
        ),
        (
            "(u8-list->bytevector '(1.0))",
            ErrorKind::Type,
            "Expected exact integer",
        ),
        (
            "(u8-list->bytevector '(bad . 2))",
            ErrorKind::Assertion,
            "Expected proper list",
        ),
        (
            "(list->string '(bad . 2))",
            ErrorKind::Type,
            "Expected proper list",
        ),
        ("(string 0)", ErrorKind::Type, "Expected character"),
    ] {
        let uncaught = vm.eval(expr).unwrap_err();
        assert_eq!(uncaught.kind, kind, "{expr}");
        let source = format!(
            "(guard (c (else (list (assertion-violation? c) (condition-message c))))\n  {expr})"
        );
        let result = vm.eval_named("字符.ss", &source).unwrap();
        assert_eq!(
            result.values,
            [format!("(#t \"字符.ss:2:3 [{}] {detail}\")", kind.code())]
        );
    }
    assert_eq!(
        vm.eval("(u8-list->bytevector '(0 255))").unwrap().values,
        ["#vu8(0 255)"]
    );
}

#[test]
fn custom_read_all_rejects_overflow_without_consuming_lookahead() {
    let mut vm = Vm::default();
    for textual in [false, true] {
        let (kind, fill, operation, next) = if textual {
            (
                "textual",
                "(string-fill! buffer #\\a)",
                "get-string-all",
                "(char->integer (get-char p))",
            )
        } else {
            (
                "binary",
                "(bytevector-fill! buffer 97)",
                "get-bytevector-all",
                "(get-u8 p)",
            )
        };
        let source = format!(
            "(import (rnrs) (rnrs mutable-strings))
             (let* ((left 1048577)
                    (p (make-custom-{kind}-input-port \"generated\"
                         (lambda (buffer start count)
                           (let ((n (min left count)))
                             {fill} (set! left (- left n)) n)) #f #f #f)))
               (list (guard (c ((implementation-restriction-violation? c) 'restriction))
                       ({operation} p) 'accepted)
                     {next} (eof-object? ({if_unit} p))))",
            if_unit = if textual { "get-char" } else { "get-u8" }
        );
        assert_eq!(vm.eval(&source).unwrap().values, ["(restriction 97 #t)"]);
        assert_eq!(vm.captured_output(), "");
        assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
    }
}

#[test]
fn complex_exp_scales_each_finite_component_before_overflow_and_recovers() {
    let mut vm = Vm::default();
    vm.eval(
        "(import (rnrs))
         (define (component-bits n)
           (let ((b (make-bytevector 8)))
             (bytevector-ieee-double-set! b 0 n (endianness big))
             (bytevector-u64-ref b 0 (endianness big))))",
    )
    .unwrap();
    for (real, imaginary, expected) in [
        (
            "710.0",
            "0.7853981633974483",
            "(9217776063826925489 9217776063826925488)",
        ),
        (
            "710.0",
            "-0.7853981633974483",
            "(9217776063826925489 18441148100681701296)",
        ),
        ("710.0", "0.0", "(9218868437227405312 0)"),
        ("710.0", "-0.0", "(9218868437227405312 9223372036854775808)"),
        ("1500.0", "0.0", "(9218868437227405312 0)"),
        (
            "1500.0",
            "-0.0",
            "(9218868437227405312 9223372036854775808)",
        ),
    ] {
        let source = format!(
            "(let ((z (exp (make-rectangular {real} {imaginary}))))
               (list (component-bits (real-part z)) (component-bits (imag-part z))))"
        );
        assert_eq!(vm.eval(&source).unwrap().values, [expected], "{source}");
        assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
    }
    assert_eq!(vm.eval("(exp #f)").unwrap_err().kind, ErrorKind::Type);
    assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
}

#[test]
fn deterministic_exp_matches_binary64_policy_on_real_and_complex_axes() {
    check(
        "(import (rnrs))
         (define (bits n)
           (let ((b (make-bytevector 8)))
             (bytevector-ieee-double-set! b 0 n (endianness big))
             (bytevector-u64-ref b 0 (endianness big))))
         (list (bits (exp 1.0))
               (bits (real-part (exp (make-rectangular 1.0 0.0))))
               (bits (real-part (exp (make-rectangular 1.0 -0.0)))))",
        "(4613303445314885482 4613303445314885482 4613303445314885482)",
    );
}

#[test]
fn complex_exp_special_values_preserve_nan_classes_and_zero_signs() {
    let mut vm = Vm::default();
    vm.eval(
        "(import (rnrs))
         (define negative-nan
           (bytevector-ieee-double-ref '#vu8(255 248 0 0 0 0 0 0) 0 (endianness big)))
         (define (exp-component-code n)
           (if (nan? n) 'nan
               (let ((b (make-bytevector 8)))
                 (bytevector-ieee-double-set! b 0 n (endianness big))
                 (bytevector-u64-ref b 0 (endianness big)))))",
    )
    .unwrap();
    for (real, imaginary, expected) in [
        ("-inf.0", "-inf.0", "(0 9223372036854775808)"),
        ("-inf.0", "+inf.0", "(0 0)"),
        ("-inf.0", "+nan.0", "(0 0)"),
        ("-inf.0", "negative-nan", "(0 9223372036854775808)"),
        ("+inf.0", "-inf.0", "(9218868437227405312 nan)"),
        ("+inf.0", "+inf.0", "(9218868437227405312 nan)"),
        ("+inf.0", "+nan.0", "(9218868437227405312 nan)"),
        ("+inf.0", "negative-nan", "(9218868437227405312 nan)"),
        ("+inf.0", "0.0", "(9218868437227405312 0)"),
        (
            "+inf.0",
            "-0.0",
            "(9218868437227405312 9223372036854775808)",
        ),
        ("+nan.0", "0.0", "(nan 0)"),
        ("+nan.0", "-0.0", "(nan 9223372036854775808)"),
        ("negative-nan", "0.0", "(nan 0)"),
        ("negative-nan", "-0.0", "(nan 9223372036854775808)"),
        ("710.0", "0.0", "(9218868437227405312 0)"),
        ("710.0", "-0.0", "(9218868437227405312 9223372036854775808)"),
        ("1500.0", "0.0", "(9218868437227405312 0)"),
        (
            "1500.0",
            "-0.0",
            "(9218868437227405312 9223372036854775808)",
        ),
        ("1.0", "+inf.0", "(nan nan)"),
        ("1.0", "-inf.0", "(nan nan)"),
        ("1.0", "+nan.0", "(nan nan)"),
        ("-inf.0", "3.0", "(9223372036854775808 0)"),
        (
            "-inf.0",
            "-3.0",
            "(9223372036854775808 9223372036854775808)",
        ),
    ] {
        let source = format!(
            "(let ((z (exp (make-rectangular {real} {imaginary}))))
               (list (exp-component-code (real-part z))
                     (exp-component-code (imag-part z))))"
        );
        assert_eq!(vm.eval(&source).unwrap().values, [expected], "{source}");
        assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
    }
    assert_eq!(vm.eval("(exp #f)").unwrap_err().kind, ErrorKind::Type);
    assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
}

#[test]
fn complex_extremes_preserve_finite_values_and_small_nonzero_components() {
    let mut vm = Vm::default();
    for sign in ["+", "-"] {
        let direction = if sign == "+" { ">" } else { "<" };
        let opposite = if sign == "+" { "<" } else { ">" };
        for (operation, compare) in [("asin", direction), ("acos", opposite)] {
            let source = format!(
                "(let ((z ({operation} 0.0{sign}1e308i)))
                  (and (finite? (real-part z)) (finite? (imag-part z))
                       ({compare} (imag-part z) 0)
                       (< (abs (- (abs (imag-part z)) 709.889355822726)) 1e-11)))"
            );
            assert_eq!(vm.eval(&source).unwrap().values, ["#t"], "{source}");
        }
        for (size, expected) in [("1e308", "1e-308"), ("1e-300", "1e-300")] {
            let source = format!(
                "(let ((z (atan 0.0{sign}{size}i)))
                  (and (finite? (real-part z)) (finite? (imag-part z))
                       ({direction} (imag-part z) 0)
                       (< (abs (- (/ (abs (imag-part z)) {expected}) 1.0)) 1e-14)))"
            );
            assert_eq!(vm.eval(&source).unwrap().values, ["#t"], "{source}");
        }
    }
    for source in [
        "(let ((z (log 1.7e308+1.7e308i)))
            (and (finite? (real-part z))
                 (< (abs (- (real-part z) 710.0734104835082)) 1e-11)
                 (> (imag-part z) 0)))",
        "(let ((z (/ 1.0+1.0i 1e-308+1e-308i)))
            (and (finite? (real-part z)) (zero? (imag-part z))
                 (< (abs (- (/ (real-part z) 1e308) 1.0)) 1e-14)))",
        "(let ((z (acos 2.0+1e-300i)))
            (and (> (real-part z) 0) (< (imag-part z) 0)
                 (< (abs (- (/ (real-part z) 5.773502691896258e-301) 1.0)) 1e-14)))",
        "(let ((z (asin 0.5+1e-300i)))
            (and (> (imag-part z) 0)
                 (< (abs (- (/ (imag-part z) 1.1547005383792515e-300) 1.0)) 1e-14)))",
    ] {
        assert_eq!(vm.eval(source).unwrap().values, ["#t"], "{source}");
    }
    assert_eq!(vm.eval("(acos #f)").unwrap_err().kind, ErrorKind::Type);
    assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
}

#[test]
fn unary_arithmetic_and_absolute_value_match_number_identity() {
    let mut vm = Vm::default();
    for operation in ["+", "*"] {
        for number in ["42", "42.0", "-0.0", "1/3", "2+3i", "+inf.0", "+nan.0"] {
            let source = format!("(let ((x {number})) (eq? x ({operation} x)))");
            assert_eq!(vm.eval(&source).unwrap().values, ["#t"], "{source}");
        }
        assert_eq!(
            vm.eval(&format!("({operation} #f)")).unwrap_err().kind,
            ErrorKind::Type
        );
        assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
    }
    for (number, same) in [
        ("42", "#t"),
        ("1/3", "#t"),
        ("42.0", "#f"),
        ("-0.0", "#f"),
        ("+inf.0", "#f"),
        ("+nan.0", "#f"),
    ] {
        let source = format!("(let ((x {number})) (eq? x (abs x)))");
        assert_eq!(vm.eval(&source).unwrap().values, [same], "{source}");
    }
    assert_eq!(vm.eval("(eqv? (abs -0.0) 0.0)").unwrap().values, ["#t"]);
    assert_eq!(
        vm.eval("(list (abs -42) (abs -1/3) (abs -inf.0))")
            .unwrap()
            .values,
        ["(42 1/3 +inf.0)"]
    );
}

#[test]
fn strict_definition_reentry_fails_without_breaking_assignment_or_interaction() {
    let body = "(define resume #f) (define passes 0)
                (define answer (call/cc (lambda (k) (set! resume k) 1)))
                (set! passes (+ passes 1)) (if (= passes 1) (resume 2) answer)";
    let mut vm = Vm::default();
    assert_eq!(
        vm.eval(&format!("(import (rnrs)) {body}"))
            .unwrap_err()
            .kind,
        ErrorKind::Assertion
    );
    assert_eq!(vm.captured_output(), "");
    assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
    assert_eq!(vm.eval(body).unwrap().values, ["2"]);
    assert_eq!(
        vm.eval("(import (rnrs)) (define x 1) (set! x 42) x")
            .unwrap()
            .values,
        ["42"]
    );
    #[cfg(feature = "std")]
    {
        let mut engine = parrot_scheme_rust::Engine::default();
        let interaction = engine.interaction().unwrap();
        for source in ["(define x 1)", "(define x 42)"] {
            interaction.evaluate("interaction.ss", source).unwrap();
        }
        assert_eq!(
            interaction.evaluate("interaction.ss", "x").unwrap().values,
            ["42"]
        );
    }
}

#[test]
fn nested_import_phase_wrappers_fail_before_output_and_vm_recovers() {
    let mut vm = Vm::default();
    for spec in [
        "(for (for (rnrs) run) run)",
        "(prefix (for (rnrs) run) p:)",
        "(only (for (rnrs) run) +)",
        "(except (for (rnrs) run) +)",
        "(rename (for (rnrs) run) (+ plus))",
        "(only (for (rnrs)))",
    ] {
        let source = format!("(import {spec}) (display 99)");
        assert_eq!(
            vm.eval(&source).unwrap_err().kind,
            ErrorKind::Library,
            "{spec}"
        );
        assert_eq!(vm.captured_output(), "", "{spec}");
        assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
    }
    assert_eq!(
        vm.eval("(import (for (prefix (rnrs) p:) run)) (p:+ 40 2)")
            .unwrap()
            .values,
        ["42"]
    );
    assert_eq!(
        vm.eval(
            "(library (quiet) (export) (import (rnrs)) (display 99))
                 (import (rnrs) (for (quiet))) 42"
        )
        .unwrap()
        .output,
        ""
    );
}

#[test]
fn list_utility_failures_preserve_callback_identity_and_validate_before_side_effects() {
    let mut vm = Vm::default();
    for name in [
        "for-all",
        "exists",
        "find",
        "filter",
        "partition",
        "remp",
        "memp",
        "assp",
        "fold-left",
        "fold-right",
        "list-sort",
    ] {
        let initial = if name.starts_with("fold-") { " 0" } else { "" };
        for input in ["'()", "'((1))"] {
            let source = format!(
                "(import (rnrs)) (let ((bad (vector 42)))
                   (guard (c ((assertion-violation? c)
                              (list (condition-who c) (condition-message c)
                                    (eq? bad (car (condition-irritants c))))))
                     ({name} bad{initial} {input})))"
            );
            assert_eq!(
                vm.eval(&source).unwrap().values,
                [format!("({name} \"Expected procedure\" #t)")],
                "{source}"
            );
            assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
        }
    }
    for name in ["filter", "partition", "remp"] {
        for setup in [
            "(let ((xs '(1 2 . 3)))",
            "(let ((xs (list 1 2))) (set-cdr! (cdr xs) xs)",
        ] {
            let source = format!(
                "(import (rnrs) (rnrs mutable-pairs)) {setup}
                   (let ((calls 0))
                     (guard (c ((assertion-violation? c) (list 'assertion calls)))
                       ({name} (lambda (x) (set! calls (+ calls 1)) #t) xs)
                       (list 'accepted calls))))"
            );
            assert_eq!(
                vm.eval(&source).unwrap().values,
                ["(assertion 0)"],
                "{source}"
            );
            assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
        }
    }
    for name in ["fold-left", "fold-right"] {
        for (args, expected) in [
            ("values 0", "(#f \"Expected at least one list\" ())"),
            ("#f 0 '(1) '()", "(#f \"Lists must have equal lengths\" ())"),
            ("+ 42 '()", "42"),
        ] {
            let source = format!(
                "(import (rnrs))
                 (guard (c ((assertion-violation? c)
                            (list (who-condition? c) (condition-message c)
                                  (condition-irritants c)))) ({name} {args}))"
            );
            assert_eq!(vm.eval(&source).unwrap().values, [expected], "{source}");
            assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
        }
    }
}

#[test]
fn predicate_traversal_preserves_list_mismatch_conditions() {
    let mut vm = Vm::default();
    for procedure in ["for-all", "exists"] {
        for (arguments, message) in [
            ("'() '(1)", "Lists must have equal lengths"),
            ("'(1) '()", "Expected pair in list traversal"),
        ] {
            let source = format!(
                "(import (rnrs))
                 (guard (c ((assertion-violation? c)
                            (list (who-condition? c) (condition-message c) (condition-irritants c))))
                   ({procedure} values {arguments}))"
            );
            assert_eq!(
                vm.eval(&source).unwrap().values,
                [format!("(#f \"{message}\" ())")]
            );
        }
    }
    assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
}

#[test]
fn ordered_callbacks_read_each_position_when_reached() {
    check(
        "(let ((v (vector 1 2)) (seen '()))
           (vector-for-each (lambda (x y) (set! seen (cons (list x y) seen))
                                        (vector-set! v 1 7)) v v)
           (equal? seen '((7 7) (1 1))))",
        "#t",
    );
    check(
        r"(import (rnrs) (rnrs mutable-strings))
          (let ((s (string #\a #\b)) (seen '()))
            (string-for-each (lambda (c) (set! seen (cons (char->integer c) seen))
                                         (string-set! s 1 (integer->char #x1f600))) s)
            (reverse seen))",
        "(97 128512)",
    );
}

#[test]
fn ordered_traversal_reentry_reads_following_positions_again() {
    check(
        "(let ((v (vector 1 2)) (resume #f) (seen '()))
           (vector-for-each (lambda (x) (set! seen (cons x seen))
                                        (when (= x 1) (call/cc (lambda (k) (set! resume k))))) v)
           (when resume (let ((k resume)) (set! resume #f) (vector-set! v 1 7) (k #t)))
           (equal? seen '(7 2 1)))",
        "#t",
    );
}

#[test]
fn traversal_errors_preserve_reference_order_payload_identity_and_vm_recovery() {
    let mut vm = Vm::default();
    for (name, input) in [
        ("map", "'(1)"),
        ("for-each", "'(1)"),
        ("vector-map", "'#(1)"),
        ("vector-for-each", "'#(1)"),
        ("string-for-each", "\"a\""),
    ] {
        let who = if name == "vector-map" { "map" } else { name };
        let source = format!(
            "(import (rnrs))
             (let ((bad (vector 42)))
               (guard (c ((assertion-violation? c)
                          (list (condition-who c) (condition-message c)
                                (eq? bad (car (condition-irritants c))))))
                 ({name} bad {input})))"
        );
        assert_eq!(
            vm.eval(&source).unwrap().values,
            [format!("({who} \"Expected procedure\" #t)")],
            "{name}"
        );
        assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
        let source = format!(
            "(import (rnrs))
             (guard (c ((assertion-violation? c)
                        (list (who-condition? c) (condition-message c)
                              (condition-irritants c))))
               ({name} values))"
        );
        let missing = if matches!(name, "vector-for-each" | "string-for-each") {
            "(#f \"embedded.ss:5:16 [arity] Procedure argument count mismatch\" ())"
        } else {
            "(#f \"Expected at least one list\" ())"
        };
        assert_eq!(vm.eval(&source).unwrap().values, [missing], "{name}");
        assert_eq!(vm.eval("(map + '(20) '(22))").unwrap().values, ["(42)"]);
    }
}

#[test]
fn cyclic_printers_raise_assertion_without_appending_partial_output() {
    for setup in [
        "(define x (list 1)) (set-cdr! x x)",
        "(define x (vector 1)) (vector-set! x 0 x)",
        "(define x (cons 1 '())) (set-car! x x)",
        "(define x (vector 1)) (define y (cons x '())) (vector-set! x 0 y)",
    ] {
        for printer in ["(write x p)", "(display x p)", "(put-datum p x)"] {
            let source = format!(
                "(import (rnrs) (rnrs mutable-pairs)) {setup}
                 (let-values (((p get) (open-string-output-port)))
                   (put-string p \"prefix\")
                   (let ((caught (guard (e ((assertion-violation? e) 'assertion)
                                          (else 'other))
                                   {printer} 'accepted)))
                     (list caught (get))))"
            );
            check(&source, "(assertion \"prefix\")");
        }
    }
}

#[test]
fn shared_acyclic_values_remain_printable_by_every_standard_printer() {
    for (setup, expected) in [
        ("(define x (list 1)) (define y (list x x))", "((1) (1))"),
        (
            "(define x (vector 1)) (define y (vector x x))",
            "#(#(1) #(1))",
        ),
        ("(define x (list 1)) (define y (cons x x))", "((1) 1)"),
    ] {
        for printer in ["(write y p)", "(display y p)", "(put-datum p y)"] {
            let source = format!(
                "(import (rnrs)) {setup}
                 (call-with-string-output-port (lambda (p) {printer}))"
            );
            assert_eq!(result(&source), [format!("\"{expected}\"")], "{source}");
        }
    }
}

#[test]
fn cyclic_results_remain_typed_and_only_external_printing_fails() {
    for setup in [
        "(define x (list 1)) (set-cdr! x x)",
        "(define x (vector 1)) (vector-set! x 0 x)",
    ] {
        let mut vm = Vm::default();
        let result = vm.eval(&format!("{setup} (values 7 x 9)")).unwrap();
        assert_eq!(result.objects.len(), 3);
        let mut printed = result.printed_values();
        assert_eq!(printed.next().unwrap().unwrap(), "7");
        assert_eq!(
            printed.next().unwrap().unwrap_err().kind,
            ErrorKind::Assertion
        );
        assert_eq!(printed.next().unwrap().unwrap(), "9");
        assert!(printed.next().is_none());
        vm.collect_garbage();
        assert_eq!(
            vm.write_value(&result.objects[1]).unwrap_err().kind,
            ErrorKind::Assertion
        );
        assert!(
            vm.debug_preview(&result.objects[1])
                .unwrap()
                .contains("#<ref:1>")
        );
        assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
    }
}

#[test]
fn exact_numbers() {
    for (s, v) in [
        ("(+ 9223372036854775807 1)", "9223372036854775808"),
        ("(/ 2 3)", "2/3"),
        ("(+ 1/3 1/6)", "1/2"),
        ("#e1.25", "5/4"),
        ("#xfeed", "65261"),
        ("#i3", "3.0"),
        ("(- 4)", "-4"),
        ("(/ 4)", "1/4"),
        ("(modulo -13 4)", "3"),
    ] {
        check(s, v);
    }
}
#[test]
fn truth_and_short_circuit() {
    for (s, v) in [
        ("(if '() 1 unbound)", "1"),
        ("(and #t 3)", "3"),
        ("(and #f missing)", "#f"),
        ("(or #f 7 missing)", "7"),
        ("(or)", "#f"),
        ("(and)", "#t"),
    ] {
        check(s, v);
    }
}
#[test]
fn closure_and_mutation() {
    check(
        "(define (counter n) (lambda () (set! n (+ n 1)) n)) (define next (counter 40)) (next) (next)",
        "42",
    );
}
#[test]
fn lexical_binding() {
    check("(let ((if +)) (if 1 2))", "3");
    check("(let ((x 7)) (let ((x 2) (y x)) (+ x y)))", "9");
    check("(let* ((x 2) (x (+ x 3))) x)", "5");
}
#[test]
fn recursive_binding() {
    check(
        "(letrec ((even (lambda (n) (if (= n 0) #t (odd (- n 1))))) (odd (lambda (n) (if (= n 0) #f (even (- n 1)))))) (even 1000))",
        "#t",
    );
    check("(letrec* ((x 3) (y (+ x 1))) y)", "4");
}
#[test]
fn uninitialized() {
    for s in [
        "(letrec* ((x y) (y 3)) x)",
        "(letrec ((x 1) (y x)) y)",
        "(letrec* ((x (begin (set! y 2) 1)) (y 3)) x)",
    ] {
        error(s, ErrorKind::Uninitialized);
    }
}
#[test]
fn internal_definition_cells() {
    check("((lambda () (define (f) x) (define x 42) (f)))", "42");
    error("((lambda () 1 (define x 2) x))", ErrorKind::Compile);
}
#[test]
fn named_let() {
    check(
        "(let ((loop 8)) (let loop ((n loop)) (if (= n 0) 42 (loop (- n 1)))))",
        "42",
    );
}
#[test]
fn rest_arguments() {
    check("((lambda (x . y) y) 1 2 3)", "(2 3)");
    check("((lambda xs xs) 1 2)", "(1 2)");
}
#[test]
fn apply_and_values() {
    check("(apply + 1 2 '(3 4))", "10");
    check("(call-with-values (lambda () (values 1 2)) +)", "3");
    assert_eq!(result("(values 1 2)"), vec!["1", "2"]);
    assert!(result("(values)").is_empty());
    error("(+ (values 1 2) 3)", ErrorKind::Values);
}
#[test]
fn continuation_escape() {
    check("(+ 1 (call/cc (lambda (k) (+ 2 (k 41)))))", "42");
    check(
        "(call-with-values (lambda () (call/cc (lambda (k) (k 1 2)))) +)",
        "3",
    );
}
#[test]
fn continuation_multishot() {
    let mut vm = Vm::default();
    assert_eq!(
        vm.eval("(define k #f) (+ 10 (call/cc (lambda (c) (set! k c) 1)))")
            .unwrap()
            .values,
        vec!["11"]
    );
    vm.collect_garbage();
    assert_eq!(vm.eval("(k 2)").unwrap().values, vec!["12"]);
    assert_eq!(vm.eval("(k 3)").unwrap().values, vec!["13"]);
}
#[test]
fn alias_and_cycles() {
    check(
        "(let* ((p (cons 1 2)) (q p)) (set-car! q 42) (car p))",
        "42",
    );
    check("(let ((p (cons 1 '()))) (set-cdr! p p) (list? p))", "#f");
    check(
        "(let ((p (cons 1 '())) (q (cons 1 '()))) (set-cdr! p p) (set-cdr! q q) (equal? p q))",
        "#t",
    );
}
#[test]
fn literal_immutability() {
    for s in [
        "(set-car! '(1 2) 3)",
        "(vector-set! '#(1) 0 3)",
        "(string-set! \"abc\" 0 #\\x)",
        "(bytevector-u8-set! #vu8(1) 0 3)",
    ] {
        error(s, ErrorKind::Assertion);
    }
}
#[test]
fn unicode_sequences() {
    check("(string-length \"你😀\")", "2");
    check("(char->integer (string-ref \"你😀\" 1))", "128512");
    check(
        "(let ((s (string-copy \"ab\"))) (string-set! s 1 #\\x) s)",
        "\"ax\"",
    );
}
#[test]
fn bytes_and_vectors() {
    check(
        "(let ((b (make-bytevector 3 -1))) (bytevector-u8-set! b 1 42) (bytevector->u8-list b))",
        "(255 42 255)",
    );
    check("(vector->list (list->vector '(1 2 3)))", "(1 2 3)");
}
#[test]
fn bounded_tail_calls_and_gc() {
    let mut vm = Vm::new(Limits {
        heap_objects: 512,
        gc_interval: 32,
        ..Limits::default()
    })
    .unwrap();
    let r = vm
        .eval("(define (sum n a) (if (= n 0) a (sum (- n 1) (+ a n)))) (sum 100000 0)")
        .unwrap();
    assert_eq!(r.values, vec!["5000050000"]);
    assert!(r.statistics.max_frames <= 3);
    assert!(r.statistics.collections > 100);
    assert!(r.statistics.heap_objects < 512);
}
#[test]
fn tail_apply() {
    let r = Vm::default()
        .eval("(define (loop n) (if (= n 0) 42 (apply loop (list (- n 1))))) (loop 10000)")
        .unwrap();
    assert_eq!(r.values, vec!["42"]);
    assert!(r.statistics.max_frames <= 3);
}
#[test]
fn slicing_and_cancel() {
    let mut vm = Vm::default();
    vm.start("(let loop () (loop))").unwrap();
    for _ in 0..10 {
        assert!(matches!(vm.run_slice(100).unwrap(), RunState::Yielded));
    }
    vm.cancel();
    assert_eq!(vm.run_slice(100).unwrap_err().kind, ErrorKind::Cancelled);
    assert_eq!(vm.eval("42").unwrap().values, vec!["42"]);
}
#[test]
fn fuel_and_output_limits() {
    let mut vm = Vm::new(Limits {
        instructions: 100,
        ..Limits::default()
    })
    .unwrap();
    assert_eq!(
        vm.eval("(let loop () (loop))").unwrap_err().kind,
        ErrorKind::Resource
    );
    let mut vm = Vm::new(Limits {
        output_bytes: 3,
        ..Limits::default()
    })
    .unwrap();
    assert_eq!(
        vm.eval("(display \"abcd\")").unwrap_err().kind,
        ErrorKind::Resource
    );
}
#[test]
fn host_capability() {
    fn assert_send<T: Send>() {}
    assert_send::<Vm>();
    let mut vm = Vm::default();
    vm.register("host-add", |args| {
        let mut n = Number::integer(0).as_integer()?;
        for a in args {
            if let Datum::Number(v) = a {
                n += v.as_integer()?;
            }
        }
        Ok(Datum::Number(Number::Exact(n.into())))
    })
    .unwrap();
    assert_eq!(vm.eval("(host-add 20 22)").unwrap().values, vec!["42"]);
    error("(host-add)", ErrorKind::Unbound);
}
#[test]
fn output_and_exit() {
    let r = Vm::default()
        .eval("(display \"Hello World\\n\") (display (+ 40 2)) (newline) (exit)")
        .unwrap();
    assert_eq!(r.output, "Hello World\n42\n");
    assert_eq!(r.exit_status, Some(0));
    assert!(r.values.is_empty());
}
#[test]
fn reader_comments() {
    check("#| a #| b |# |# #; (ignored x) [ + 1 2]", "3");
    check("'a\\x20;b", "a\\x20;b");
    check("'(#t . #f)", "(#t . #f)");
}
#[test]
fn malformed_reader() {
    for s in [
        "(a]",
        "(a . b c)",
        "#vu8(256)",
        "\"\\xD800;\"",
        "#\\x110000",
        "#e1/0",
    ] {
        assert!(read(s, &Limits::default()).is_err(), "{s}");
    }
}
#[test]
fn retained_code_and_globals() {
    let mut vm = Vm::default();
    vm.eval("(define (f x) (+ x 1))").unwrap();
    for _ in 0..20 {
        vm.collect_garbage();
        assert_eq!(vm.eval("(f 41)").unwrap().values, vec!["42"]);
    }
}

#[test]
fn standard_control() {
    check(
        "(cond (#f 0) ((+ 1 2) => (lambda (x) (+ x 39))) (else 0))",
        "42",
    );
    check("(case 2 ((1 3) 0) ((2 4) 42))", "42");
    check(
        "(let ((f (case-lambda (() 0) ((x . y) (+ x (length y)))))) (f 40 1 2))",
        "42",
    );
    check(
        "(let ((x 7)) (let-values (((x y) (values 1 2)) ((z) (values x))) (+ x y z)))",
        "10",
    );
    check(
        "(let*-values (((x y) (values 1 2)) ((z) (values (+ x y)))) (+ x y z))",
        "6",
    );
    check(
        "(let-values (((x . y) (values 1 2 3))) (cons x y))",
        "(1 2 3)",
    );
    error("(let-values (((x y) (values 1))) x)", ErrorKind::Arity);
}

#[test]
fn core_binding_identity() {
    check("((lambda (begin) (begin 20 22)) +)", "42");
    check("(let ((lambda +)) (let ((x 42)) x))", "42");
    check("(let ((\\x0;lambda 7)) \\x0;lambda)", "7");
    check("((lambda (x) (define x 42) x) 3)", "42");
    check("(= 9007199254740993 9007199254740992.0)", "#f");
    check("(< 9007199254740992.0 9007199254740993)", "#t");
}

#[test]
fn deep_values_receiver_chain_is_trampolined() {
    let mut vm = Vm::new(Limits {
        heap_objects: 512,
        gc_interval: 16,
        ..Limits::default()
    })
    .unwrap();
    let result=vm.eval("(define (loop n) (if (= n 0) 42 (call-with-values (lambda () (loop (- n 1))) values))) (loop 2000)").unwrap();
    assert_eq!(result.values, vec!["42"]);
    assert!(result.statistics.max_frames >= 2000);
}
#[test]
fn large_hashtable_hints_preserve_copies_and_survive_invalid_clear() {
    let mut vm = parrot_scheme_rust::Vm::default();
    let source = r#"(import (rnrs))
        (define hint (expt 2 100))
        (define (check h)
          (hashtable-set! h 'old 42)
          (let ((snapshot (hashtable-copy h)))
            (hashtable-clear! h hint)
            (hashtable-set! h 'new 7)
            (guard (c ((assertion-violation? c)
                       (list (hashtable-size h) (hashtable-ref snapshot 'old #f)
                             (hashtable-ref h 'old #f) (hashtable-ref h 'new #f))))
              (hashtable-clear! h -1) 'unexpected)))
        (map check (list (make-eq-hashtable hint) (make-eqv-hashtable hint)
                         (make-hashtable symbol-hash eq? hint)))"#;
    assert_eq!(
        vm.eval(source).unwrap().values,
        ["((1 42 #f 7) (1 42 #f 7) (1 42 #f 7))"]
    );
}
#[test]
fn premature_global_assignment_raises_at_the_write() {
    let definitions = "(define events '())
        (define (write-early!) (set! later (begin (set! events (cons 'rhs events)) 9))
          (set! events (cons 'leaked events)))
        (define status (guard (c ((assertion-violation? c) 'caught)) (write-early!) 'accepted))
        (define later 42)
        (define (observe) (set! later (+ 1 later)) (list status later events))";
    let expected = ["(caught 43 (rhs))"];
    let mut program = Vm::default();
    let result = program
        .eval(&format!("(import (rnrs)) {definitions} (observe)"))
        .unwrap();
    assert_eq!(result.values, expected);

    let mut library = Vm::default();
    library
        .add_library_source_named(
            "sample.sls",
            &format!("(library (sample) (export observe) (import (rnrs)) {definitions})"),
        )
        .unwrap();
    let result = library
        .eval_named("use.ss", "(import (rnrs) (sample)) (observe)")
        .unwrap();
    assert_eq!(result.values, expected);
}

#[test]
fn assignment_checks_the_binding_before_requiring_a_single_value() {
    for rhs in ["(values)", "(values 1 2)"] {
        for (program, kind) in [
            (
                format!("(set! later {rhs}) (define later 42)"),
                ErrorKind::Uninitialized,
            ),
            (
                format!("(letrec* ((a (set! b {rhs})) (b 42)) b)"),
                ErrorKind::Uninitialized,
            ),
            (
                format!("(define later 42) (set! later {rhs})"),
                ErrorKind::Values,
            ),
        ] {
            let err = Vm::default()
                .eval(&format!("(import (rnrs)) {program}"))
                .unwrap_err();
            assert_eq!(err.kind, kind, "{program}");
        }
    }
}

#[test]
fn syntax_cycle_detection_distinguishes_cycles_from_shared_subtrees() {
    let mut vm = Vm::default();
    vm.enable_interaction().unwrap();
    vm.eval("(define leaf (list 1 2)) (define shared (vector leaf leaf))")
        .unwrap();
    for program in [
        "(syntax->datum shared)",
        "(syntax->datum (datum->syntax #'here shared))",
    ] {
        assert_eq!(vm.eval(program).unwrap().values, ["#((1 2) (1 2))"]);
    }
    vm.eval("(define ring (list 1)) (set-cdr! ring ring)")
        .unwrap();
    for program in [
        "(syntax->datum ring)",
        "(datum->syntax #'here ring)",
        "(generate-temporaries ring)",
        "(syntax-case ring () ((x ...) #t) (_ #f))",
    ] {
        let error = vm.eval(program).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Assertion, "{program}: {error:?}");
        assert!(
            error.message.contains("Cyclic syntax"),
            "{program}: {error:?}"
        );
    }
    assert_eq!(
        vm.eval("(syntax-case (list leaf leaf) () ((x ...) (syntax->datum #'(x ...))))")
            .unwrap()
            .values,
        ["((1 2) (1 2))"]
    );
}

#[test]
fn environment_reports_version_errors_at_the_call_and_selects_the_highest_match() {
    let libs = "(library (v (1)) (export x) (import (rnrs)) (define x 1))\n\
                (library (v (2)) (export x) (import (rnrs)) (define x 2))\n\
                (import (rnrs) (rnrs eval))\n";
    for (spec, message) in [
        ("(v (or () (unknown)))", "Invalid version reference"),
        ("(rnrs ((not)))", "Subversion not requires one operand"),
        (
            "(v ((>= 1 2)))",
            "Subversion comparison requires one integer",
        ),
        ("(v (-1))", "Expected nonnegative version number"),
        (
            "(rnrs base (7))",
            "No matching standard library version: [rnrs, base]",
        ),
        (
            "(missing group (unknown))",
            "No matching library: [missing, group]",
        ),
    ] {
        let source = format!(
            "{libs}(guard (c (else (list (assertion-violation? c) (condition-message c))))\n  (environment '{spec}))"
        );
        let result = Vm::default().eval_named("versions.ss", &source).unwrap();
        assert_eq!(
            result.values,
            [format!("(#t \"versions.ss:5:3 [library] {message}\")")],
            "{spec}"
        );
    }
    let source =
        format!("{libs}(list (eval 'x (environment '(v))) (eval 'x (environment '(v (1)))))");
    assert_eq!(result(&source), ["(2 1)"]);
}
