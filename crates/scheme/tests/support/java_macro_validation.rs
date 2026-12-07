use parrot_scheme_rust::{ErrorKind, HostIo, HostIoResult, HostStream, Vm};
use std::sync::{Arc, Mutex};

#[test]
fn empty_repeated_prefix_preserves_dotted_template_tail() {
    let rules = "(syntax-rules () ((_ (x ...) tail) (x ... . tail)))";
    for transformer in [rules.to_string(), format!("(let () {rules})")] {
        let program = format!(
            "(define-syntax emit {transformer}) \
             (let ((v 42)) (list (emit () v) (emit () 7) (emit (+ 40) (2)) (emit () (+ 3 5))))"
        );
        assert_eq!(
            Vm::default().eval(&program).unwrap().values,
            ["(42 7 42 8)"]
        );
    }
}

#[test]
fn lower_rank_repetitions_consume_inner_coordinates() {
    let rules = "(syntax-rules () ((_ (x ...) ((y ...) ...)) '(((x y) ...) ...)))";
    for transformer in [rules.to_string(), format!("(let () {rules})")] {
        let eval =
            |call: &str| Vm::default().eval(&format!("(define-syntax zip {transformer}) {call}"));
        assert_eq!(
            eval("(zip (a b) ((1 2) (3 4)))").unwrap().values,
            ["(((a 1) (b 2)) ((a 3) (b 4)))"]
        );
        assert_eq!(
            eval("(zip (a b) ((1 2) (3)))").unwrap_err().kind,
            ErrorKind::Syntax
        );
    }
}

#[test]
fn syntax_object_depth_is_catchable_and_preserves_the_input_after_failure() {
    let mut vm = Vm::default();
    for operation in ["syntax->datum", "datum->syntax"] {
        for constructor in ["(list v)", "(vector v)"] {
            for depth in [126, 128, 129, 256] {
                let call = if operation == "datum->syntax" {
                    "(datum->syntax #'anchor v)"
                } else {
                    "(syntax->datum v)"
                };
                let source = format!(
                    "(import (rnrs)) (let loop ((n {depth}) (v 'x)) \
                     (if (= n 0) (guard (c ((implementation-restriction-violation? c) \
                       (and (not (assertion-violation? c)) \
                         (let walk ((left {depth}) (p v)) \
                           (if (= left 0) (eq? p 'x) \
                             (walk (- left 1) (if (pair? p) (car p) (vector-ref p 0)))))))) \
                       {call} 'accepted) (loop (- n 1) {constructor})))"
                );
                assert_eq!(
                    vm.eval(&source).unwrap().values,
                    [if depth <= 128 { "accepted" } else { "#t" }],
                    "{operation}/{constructor}/{depth}"
                );
                assert_eq!(vm.eval("(+ 20 22)").unwrap().values, ["42"]);
            }
        }
    }
}

#[test]
fn syntax_rules_reject_multiple_repetitions_in_direct_and_derived_transformers() {
    let mut vm = Vm::default();
    for derived in [false, true] {
        for pattern in [
            "(_ (a ... b ...))",
            "(_ #(a ... b ...))",
            "(_ (a ... b ... . tail))",
            "(_ (_ ... b ...))",
            "(_ (a ... 1 b ...))",
            "(_ ((a ... b ...)))",
            "(_ a ... b ...)",
        ] {
            let transformer = format!("(syntax-rules () ({pattern} 'accepted))");
            let transformer = if derived {
                format!("(let () {transformer})")
            } else {
                transformer
            };
            for used in [false, true] {
                let tail = if used { "(m '())" } else { "42" };
                let source = format!(
                    "(import (rnrs)) (display 'wrong) (define-syntax m {transformer}) {tail}"
                );
                let error = vm.eval_named("rules-pattern.ss", &source).unwrap_err();
                assert_eq!(
                    error.kind,
                    ErrorKind::Syntax,
                    "derived={derived}, {pattern}"
                );
                assert_eq!(error.span.unwrap().name, "rules-pattern.ss");
                assert!(vm.captured_output().is_empty());
                assert_eq!(vm.eval("42").unwrap().values, ["42"]);
            }
        }
        for (pattern, template, argument, expected) in [
            ("(_ (a ... b))", "(a ... b)", "(1 2 3)", "(1 2 3)"),
            (
                "(_ ((a ...) (b ...)))",
                "((a ...) (b ...))",
                "((1 2) (3 4))",
                "((1 2) (3 4))",
            ),
            (
                "(_ ((a ...) ...))",
                "((a ...) ...)",
                "((1 2) () (3))",
                "((1 2) () (3))",
            ),
        ] {
            let transformer = format!("(syntax-rules () ({pattern} '{template}))");
            let transformer = if derived {
                format!("(let () {transformer})")
            } else {
                transformer
            };
            let source = format!("(import (rnrs)) (define-syntax m {transformer}) (m {argument})");
            assert_eq!(vm.eval(&source).unwrap().values, [expected]);
            assert_eq!(vm.eval("42").unwrap().values, ["42"]);
        }
    }
}

#[test]
fn syntax_case_rejects_multiple_repetitions_before_execution_and_recovers() {
    let mut vm = Vm::default();
    for pattern in [
        "(a ... b ...)",
        "#(a ... b ...)",
        "(a ... b ... . tail)",
        "(_ ... b ...)",
        "(a ... 1 b ...)",
        "((a ... b ...))",
    ] {
        for used in [false, true] {
            let call = if used { "(f '())" } else { "42" };
            let source = format!(
                "(import (rnrs)) (display 'wrong) \
                 (define (f x) (syntax-case x () ({pattern} 'accepted))) {call}"
            );
            let error = vm.eval_named("pattern-validation.ss", &source).unwrap_err();
            assert_eq!(error.kind, ErrorKind::Syntax, "{pattern}, used={used}");
            assert_eq!(error.span.unwrap().name, "pattern-validation.ss");
            assert!(vm.captured_output().is_empty());
            assert_eq!(vm.eval("42").unwrap().values, ["42"]);
        }
    }
    for (body, expected) in [
        (
            "(syntax-case '(1 2 3) () ((a ... b) (syntax->datum (syntax (a ... b)))))",
            "(1 2 3)",
        ),
        (
            "(syntax-case '((1 2) (3 4)) () (((a ...) (b ...)) (syntax->datum (syntax ((a ...) (b ...))))))",
            "((1 2) (3 4))",
        ),
        (
            "(syntax-case '((1 2) () (3)) () (((a ...) ...) (syntax->datum (syntax ((a ...) ...)))))",
            "((1 2) () (3))",
        ),
    ] {
        assert_eq!(
            vm.eval(&format!("(import (rnrs)) {body}")).unwrap().values,
            [expected]
        );
        assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    }
}

#[test]
fn syntax_case_decomposes_cyclic_lists_before_matching_and_keeps_shared_input() {
    let mut vm = Vm::default();
    for (pattern, result, expected) in [
        ("(a . rest)", "(eq? (syntax rest) x)", "assertion"),
        ("(a)", "'matched", "assertion"),
        ("(2)", "'matched", "assertion"),
        ("(a ...)", "'matched", "assertion"),
        ("_", "'matched", "matched"),
        ("a", "(eq? (syntax a) x)", "#t"),
    ] {
        let source = format!(
            "(import (rnrs) (rnrs mutable-pairs)) (let ((x (list 1))) (set-cdr! x x) \
             (guard (c ((assertion-violation? c) 'assertion)) \
             (syntax-case x () ({pattern} {result}) (_ 'no))))"
        );
        assert_eq!(vm.eval(&source).unwrap().values, [expected], "{pattern}");
        assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    }
    for (body, expected) in [
        (
            "(let ((tail (list 2 3))) (let ((x (cons 1 tail))) (syntax-case x () ((a . rest) (eq? (syntax rest) tail)))))",
            "#t",
        ),
        (
            "(syntax-case (cons 1 42) () ((a . rest) (syntax rest)))",
            "42",
        ),
        (
            "(let ((tail (list 2 3))) (syntax-case (vector tail tail) () (#(a b) (eq? (syntax a) (syntax b)))))",
            "#t",
        ),
    ] {
        assert_eq!(
            vm.eval(&format!("(import (rnrs)) {body}")).unwrap().values,
            [expected]
        );
        assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    }
}

#[derive(Default)]
struct Output(Mutex<Vec<u8>>);
impl HostIo for Output {
    fn read(&self, _: &mut [u8]) -> HostIoResult<usize> {
        Ok(0)
    }
    fn write(&self, _: HostStream, bytes: &[u8]) -> HostIoResult<()> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(())
    }
    fn flush(&self, _: HostStream) -> HostIoResult<()> {
        Ok(())
    }
}
#[test]
fn unused_rule_templates_are_checked_in_direct_and_procedural_transformers() {
    for derived in [false, true] {
        for rule in [
            "((_ (x ...)) x)",
            "((_ x) '(fixed ...))",
            "((_ x) ...)",
            "((_ x) (... x x))",
            "((_ (x ...)) '(x ... ...))",
        ] {
            let form = format!("(syntax-rules () {rule})");
            let form = if derived {
                format!("(let () {form})")
            } else {
                form
            };
            let source = format!("(import (rnrs)) (define-syntax m {form}) 'not-rejected");
            let error = Vm::default()
                .eval_named("template-validation.ss", &source)
                .unwrap_err();
            assert_eq!(error.kind, ErrorKind::Syntax, "{form}");
            assert_eq!(error.span.unwrap().name, "template-validation.ss");
        }
    }
}
#[test]
fn malformed_templates_prevent_all_top_level_and_library_execution() {
    for source in [
        "(import (rnrs)) (display 'wrong) (define-syntax m (syntax-rules () ((_ (x ...)) x)))",
        "(library (bad-template) (export) (import (rnrs)) (define-syntax m (syntax-rules () ((_ (x ...)) x))) (display 'wrong)) (import (rnrs) (bad-template))",
    ] {
        let output = Arc::new(Output::default());
        let mut vm = Vm::default();
        vm.set_host_io(Some(output.clone())).unwrap();
        let error = vm.eval_named("template-validation.ss", source).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Syntax);
        assert!(output.0.lock().unwrap().is_empty());
    }
}

#[test]
fn vector_template_heads_are_not_list_ellipsis_escapes() {
    for route in ["direct", "derived", "syntax-case"] {
        for (pattern, template, argument, expected) in [
            ("x", "#(... x)", "41", None),
            ("x", "'(#(... x))", "41", None),
            ("x", "'(... (x ... ...))", "41", Some("(41 ... ...)")),
            ("x", "'(... #(x ...))", "41", Some("#(41 ...)")),
            ("(x ...)", "'#(x ...)", "(1 2)", Some("#(1 2)")),
        ] {
            let mut transformer = if route == "syntax-case" {
                format!("(lambda (stx) (syntax-case stx () ((_ {pattern}) (syntax {template}))))")
            } else {
                format!("(syntax-rules () ((_ {pattern}) {template}))")
            };
            if route == "derived" {
                transformer = format!("(let () {transformer})");
            }
            let mut vm = Vm::default();
            let body = format!("(define-syntax m {transformer})");
            if let Some(expected) = expected {
                let source = format!("(import (rnrs)) {body} (m {argument})");
                assert_eq!(vm.eval(&source).unwrap().values, [expected], "{route}");
            } else {
                for used in [false, true] {
                    let tail = if used { "(m 41)" } else { "42" };
                    let source = format!("(import (rnrs)) {body} (display 'wrong) {tail}");
                    let result = vm.eval(&source);
                    assert_eq!(
                        result
                            .expect_err(&format!("{route}, used={used}, {source}"))
                            .kind,
                        ErrorKind::Syntax,
                        "{route}"
                    );
                    assert!(vm.captured_output().is_empty(), "{route}");
                    assert_eq!(vm.eval("42").unwrap().values, ["42"]);
                }
                let source = format!(
                    "(import (rnrs) (rnrs eval)) (guard (c ((syntax-violation? c) #t) (else #f)) (eval '(let () {body} 42) (environment '(rnrs))) #f)"
                );
                assert_eq!(vm.eval(&source).unwrap().values, ["#t"], "{route}");
            }
            assert_eq!(vm.eval("42").unwrap().values, ["42"]);
        }
    }
}
