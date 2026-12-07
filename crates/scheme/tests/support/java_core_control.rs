use parrot_scheme_rust::{Evaluation, Vm};

const IMPORTS: &str = "(import (for (rnrs) run expand) (rnrs eval)) ";
const TAIL_CONTEXTS: &[&str] = &[
    "%s",
    "(if #t %s 0)",
    "(if #f 0 %s)",
    "(if #t %s)",
    "(begin (values 1 2) %s)",
    "((lambda () (values) %s))",
    "(let ((x 1)) %s)",
    "(let* ((x 1) (x 2)) %s)",
    "(letrec ((x (lambda () 1))) %s)",
    "(letrec* ((x 1) (y x)) %s)",
    "(let-values (((x y) (values 1 2))) %s)",
    "(let*-values (((x) 1) ((x) x)) %s)",
    "(let named () %s)",
    "(cond (#f 0) (#t %s))",
    "(cond (#f 0) (else %s))",
    "(cond (42 => (lambda (x) %s)))",
    "(case 'x ((y) 0) ((x) %s))",
    "(case 'x (else %s))",
    "(and #t %s)",
    "(or #f %s)",
    "(when #t %s)",
    "(unless #f %s)",
    "(do ((x 1)) (#t %s))",
    "((case-lambda (() %s)))",
    "(apply (lambda () %s) '())",
    "(call-with-values (lambda () (values)) (lambda () %s))",
    "(call/cc (lambda (k) %s))",
    "(call-with-current-continuation (lambda (k) %s))",
    "(let-syntax ((m (syntax-rules () ((_ x) x)))) (m %s))",
    "(letrec-syntax ((m (syntax-rules () ((_ x) x)))) (m %s))",
    "(syntax-case #'x () (_ %s))",
    "(with-syntax ((x #'1)) %s)",
    "(guard (c (else %s)) (raise #f))",
];

fn run(body: &str) -> Evaluation {
    Vm::default()
        .eval_named("core-control.ss", &format!("{IMPORTS}{body}"))
        .unwrap_or_else(|error| panic!("{body}: {error:?}"))
}
fn value(body: &str, expected: &str) {
    assert_eq!(run(body).values, [expected], "{body}");
}
fn rejected(body: &str) {
    value(
        &format!("(guard (c ((assertion-violation? c) #t) (else #f)) {body} #f)"),
        "#t",
    );
}

#[test]
fn all_tail_contexts_preserve_zero_one_and_many_values() {
    assert_eq!(TAIL_CONTEXTS.len(), 33);
    for context in TAIL_CONTEXTS {
        for (values, expected) in [
            ("(values)", "()"),
            ("(values 7)", "(7)"),
            ("(values 7 8 9)", "(7 8 9)"),
        ] {
            value(
                &format!(
                    "(call-with-values (lambda () {}) list)",
                    context.replace("%s", values)
                ),
                expected,
            );
        }
    }
}

#[test]
fn every_tail_context_keeps_bounded_frames_for_3000_calls() {
    for context in TAIL_CONTEXTS {
        let expression = context.replace("%s", "(loop (- n 1))");
        let result = run(&format!(
            "(define (loop n) (if (= n 0) 42 {expression})) (loop 3000)"
        ));
        assert_eq!(result.values, ["42"], "{context}");
        assert!(
            result.statistics.max_frames < 12,
            "{context}: {}",
            result.statistics.max_frames
        );
    }
}

#[test]
fn nonfinal_sequence_contexts_discard_every_value_count() {
    for context in [
        "((lambda () %s 42))",
        "(let () %s 42)",
        "(let* () %s 42)",
        "(letrec () %s 42)",
        "(letrec* () %s 42)",
        "(let-values () %s 42)",
        "(let*-values () %s 42)",
        "(begin %s 42)",
        "(cond (#t %s 42))",
        "(case 'x ((x) %s 42))",
        "(when #t %s 42)",
        "(unless #f %s 42)",
        "(do () (#t %s 42))",
        "((case-lambda (() %s 42)))",
    ] {
        for expression in ["(values)", "(values 1 2 3)"] {
            value(&context.replace("%s", expression), "42");
        }
    }
}

#[test]
fn control_arity_and_actual_callback_domains_match_original_matrix() {
    for (name, arity) in [
        ("call/cc", 1),
        ("call-with-current-continuation", 1),
        ("call-with-values", 2),
        ("dynamic-wind", 3),
    ] {
        for count in [arity - 1, arity + 1] {
            rejected(&format!("({name}{})", " #f".repeat(count)));
        }
    }
    for form in [
        "(apply)",
        "(apply values)",
        "(apply #f '())",
        "(apply values '(1 . 2))",
        "(call/cc #f)",
        "(call/cc (lambda () 1))",
        "(call-with-values #f list)",
        "(call-with-values values #f)",
        "(call-with-values (lambda (x) x) list)",
        "(call-with-values (lambda () (values 1 2)) (lambda (x) x))",
        "(dynamic-wind #f values values)",
        "(dynamic-wind values #f values)",
        "(dynamic-wind values values #f)",
    ] {
        rejected(form);
    }
}

#[test]
fn syntax_object_arity_and_identifier_domains_match_original_matrix() {
    for (name, min, max) in [
        ("identifier?", 1, 1),
        ("bound-identifier=?", 2, 2),
        ("free-identifier=?", 2, 2),
        ("syntax->datum", 1, 1),
        ("datum->syntax", 2, 2),
        ("generate-temporaries", 1, 1),
        ("make-variable-transformer", 1, 1),
        ("syntax-violation", 3, 4),
    ] {
        for count in [min - 1, max + 1] {
            rejected(&format!("({name}{})", " #f".repeat(count)));
        }
    }
    for name in ["bound-identifier=?", "free-identifier=?"] {
        rejected(&format!("({name} #'x 'x)"));
        rejected(&format!("({name} 'x #'x)"));
    }
    for form in [
        "(datum->syntax #f 'x)",
        "(datum->syntax #'(x) 'x)",
        "(generate-temporaries #f)",
        "(generate-temporaries '(a . b))",
        "(make-variable-transformer #f)",
        "(syntax-violation 1 \"x\" #f)",
        "(syntax-violation #f 1 #f)",
    ] {
        rejected(form);
    }
}

#[test]
fn auxiliary_syntax_is_rejected_as_bare_identifier_and_application() {
    for keyword in [
        "else",
        "=>",
        "unquote",
        "unquote-splicing",
        "_",
        "...",
        "unsyntax",
        "unsyntax-splicing",
    ] {
        for form in [keyword.to_owned(), format!("({keyword})")] {
            value(
                &format!(
                    "(guard (c ((syntax-violation? c) #t) (else #f)) (eval '{form} (environment '(rnrs))) #f)"
                ),
                "#t",
            );
        }
    }
}

#[test]
fn jvm_workspace_assert_updates_preserve_expression_context_hygiene_and_eval() {
    let mut vm = Vm::default();
    for (source, expected) in [
        ("(assert 0)", "0"),
        ("(assert 'ok)", "ok"),
        ("(+ 1 (assert 42))", "43"),
        ("((lambda () (assert 42)))", "42"),
        (
            "(let ((count 0)) (guard (c ((assertion-violation? c) count))
               (assert (begin (set! count (+ count 1)) #f))))",
            "1",
        ),
        (
            "(let ((if #f) (or #f) (temporary #f) (assertion-violation #f)) (assert 42))",
            "42",
        ),
        (
            "(let ((if #f) (or #f) (assertion-violation #f))
               (guard (c ((assertion-violation? c) (message-condition? c))) (assert #f)))",
            "#t",
        ),
        (
            "(define-syntax checked (syntax-rules () ((_ x) (assert x)))) (checked 42)",
            "42",
        ),
        ("(eval '(assert 42) (environment '(rnrs)))", "42"),
    ] {
        assert_eq!(
            vm.eval(&format!("{IMPORTS}{source}")).unwrap().values,
            [expected],
            "{source}"
        );
        assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
    }
}

#[test]
fn assert_preserves_the_original_true_value_once_and_matches_jvm_conditions() {
    for expression in ["42", "#t", "'()", "\"value\"", "(vector 1)", "(list 1)"] {
        value(
            &format!("(let ((x {expression})) (eq? (assert x) x))"),
            "#t",
        );
    }
    value(
        "(let ((n 0)) (let ((v (assert (begin (set! n (+ n 1)) 42)))) (list v n)))",
        "(42 1)",
    );
    value(
        "(guard (c ((condition? c) (list (assertion-violation? c) (message-condition? c) (who-condition? c) (condition-irritants c)))) (assert (= 1 2)))",
        "(#t #t #f ((= 1 2)))",
    );
    rejected("(assert (values))");
    rejected("(assert (values 1 2))");
    value("(let ((if #f) (assertion-violation #f)) (assert 42))", "42");
}

#[test]
fn and_checks_nonfinal_value_counts_and_keeps_tail_values() {
    rejected("(and (values) #t)");
    rejected("(and (values 1 2) #t)");
    value("(and #f (raise 'unreachable))", "#f");
    value(
        "(call-with-values (lambda () (and #t (values 1 2))) list)",
        "(1 2)",
    );
}

#[test]
fn procedure_definition_with_only_rest_formal_collects_all_arguments() {
    value(
        "(let () (define (collect . args) args) (list (collect) (collect 1 2 3)))",
        "(() (1 2 3))",
    );
    value(
        "(guard (c ((syntax-violation? c) #t) (else #f)) (eval '(let () (define (collect . 42) 0) (collect)) (environment '(rnrs))) #f)",
        "#t",
    );
}
