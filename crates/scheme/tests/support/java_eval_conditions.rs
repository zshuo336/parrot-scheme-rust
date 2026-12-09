use parrot_scheme_rust::Vm;

#[test]
fn eval_rejects_unspecified_in_every_datum_position_and_recovers() {
    let mut vm = Vm::default();
    for expression in [
        "u",
        "(list 'quote u)",
        "(list '+ 1 u)",
        "(cons 'quote u)",
        "(vector u)",
        "(list 'quote (vector (list u)))",
        "(list 'quote (cons 1 u))",
        "(list 'if #t 42 u)",
        "(list 'begin '(display 99) u)",
    ] {
        let source = format!(
            "(import (rnrs) (rnrs eval))
             (let ((u (if #f #f)) (env (environment '(rnrs))))
               (guard (c ((assertion-violation? c) 'assertion) (else 'wrong))
                 (eval {expression} env) 'accepted))"
        );
        let result = vm.eval(&source).unwrap();
        assert_eq!(result.values, ["assertion"], "{expression}");
        assert_eq!(result.output, "", "{expression}");
        assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
    }
    assert_eq!(
        vm.eval("(import (rnrs) (rnrs eval)) (let ((x (list 1 2))) (eval (list 'quote (vector x x)) (environment '(rnrs))))")
            .unwrap().values,
        ["#((1 2) (1 2))"]
    );
    let result = vm.eval("(if #f #f)").unwrap();
    assert!(result.values.is_empty());
    assert_eq!(result.objects.len(), 1);
    assert_eq!(
        vm.export_value(&result.objects[0]).unwrap(),
        parrot_scheme_rust::Datum::Unspecified
    );
}

fn classify(expression: &str, environment: &str) -> String {
    Vm::default().eval(&format!("(import (rnrs) (rnrs eval)) (guard (c (else (list (assertion-violation? c) (syntax-violation? c)))) (eval '{expression} {environment}))")).expect(expression).values.pop().unwrap()
}
fn standard(expression: &str) -> String {
    classify(expression, "(environment '(rnrs))")
}
#[test]
fn immutable_environment_assignments_are_syntax_violations_even_in_uncalled_code() {
    for expression in [
        "(set! + 2)",
        "(lambda () (set! + 2))",
        "(lambda () (lambda () (set! + 2)))",
        "(if #f (set! + 2) 42)",
        "(begin 42 (set! + 2))",
    ] {
        assert_eq!(standard(expression), "(#f #t)", "{expression}");
    }
}
#[test]
fn transformed_imports_preserve_assignment_syntax_checks() {
    for (expression, environment) in [
        ("(set! sum 2)", "(environment '(rename (rnrs) (+ sum)))"),
        ("(r:set! r:+ 2)", "(environment '(prefix (rnrs) r:))"),
        ("(set! + 2)", "(environment '(only (rnrs) set! +))"),
    ] {
        assert_eq!(classify(expression, environment), "(#f #t)");
    }
}
#[test]
fn macro_expansion_and_identifier_setters_preserve_condition_classification() {
    for expression in [
        "(let-syntax ((m (syntax-rules () ((_ x) (set! x 2))))) (m +))",
        "(let-syntax ((m (lambda (stx) (syntax-case stx () ((_ x) #'(set! x 2)))))) (m +))",
        "(let-syntax ((x (identifier-syntax (id +) ((set! id value) (set! + value))))) (set! x 2))",
    ] {
        assert_eq!(standard(expression), "(#f #t)", "{expression}");
    }
}
#[test]
fn local_assignments_and_quoted_forms_remain_legal() {
    for (expression, expected) in [
        ("(let ((+ 1)) ((lambda () (set! + 42))) +)", "42"),
        ("((lambda () (define x 1) (set! x 42) x))", "42"),
        ("'(set! + 2)", "(set! + 2)"),
        (
            "(let ((x 1)) (let-syntax ((m (syntax-rules () ((_ t) (set! t 42))))) (m x)) x)",
            "42",
        ),
    ] {
        assert_eq!(standard(expression), expected);
    }
}
#[test]
fn syntax_errors_keep_syntax_conditions() {
    for expression in [
        "(define x 1)",
        "(begin (define x 1) x)",
        "(set! missing 1)",
        "(set! +)",
        "(if #t)",
    ] {
        assert_eq!(standard(expression), "(#f #t)", "{expression}");
    }
}
#[test]
fn transformer_compilation_has_an_independent_syntax_context() {
    assert_eq!(
        standard("(let-syntax ((m (begin (set! + 2) (syntax-rules () ((_) 42))))) (m))"),
        "(#f #t)"
    );
}
#[test]
fn nested_eval_preserves_syntax_classification() {
    assert_eq!(
        classify(
            "(eval '(set! + 2) (environment '(rnrs)))",
            "(environment '(rnrs) '(rnrs eval))"
        ),
        "(#f #t)"
    );
}

#[test]
fn eval_preserves_simple_syntax_and_message_components_and_original_form() {
    let mut vm = Vm::default();
    for expr in [
        "'(if #t)",
        "'(set! + 42)",
        "'(define x 1)",
        "(let ((v (vector 0))) (vector-set! v 0 v) v)",
        "(let ((p (list 0))) (set-cdr! p p) p)",
    ] {
        let code = format!("(import (rnrs) (rnrs eval) (rnrs mutable-pairs))
          (let ((expr {expr}) (env (environment '(rnrs))))
            (guard (c (else
              (let ((parts (simple-conditions c)))
               (list (length parts) (syntax-violation? (car parts))
                     (message-condition? (cadr parts)) (who-condition? c)
                     (irritants-condition? c) (eq? expr (syntax-violation-form c))
                     (syntax-violation-subform c) (positive? (string-length (condition-message c)))))))
              (eval expr env)))");
        assert_eq!(
            vm.eval(&code).unwrap().values,
            ["(2 #t #t #f #f #t #f #t)"],
            "{expr}"
        );
        let failure = vm.eval(&format!("(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) (eval {expr} (environment '(rnrs)))")).unwrap_err();
        assert_eq!(
            failure.kind,
            parrot_scheme_rust::ErrorKind::Syntax,
            "{expr}"
        );
    }
}

#[test]
fn invalid_eval_objects_and_environments_raise_assertions() {
    let mut vm = Vm::default();
    for call in [
        "(eval 7 #f)",
        "(eval 7 (list 1))",
        "(eval + env)",
        "(eval (list 'quote (vector env)) env)",
    ] {
        let failure = vm
            .eval(&format!(
                "(import (rnrs) (rnrs eval)) (let ((env (environment '(rnrs)))) {call})"
            ))
            .unwrap_err();
        assert_eq!(
            failure.kind,
            parrot_scheme_rust::ErrorKind::Assertion,
            "{call}"
        );
    }
    assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
}
