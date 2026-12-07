use parrot_scheme_rust::{ErrorKind, Vm};

fn violation(source: &str, name: &str) {
    let error = Vm::default()
        .eval_named(
            "expansion-bindings.ss",
            &format!("(import (rnrs)) {source}"),
        )
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Syntax, "{source}: {error:?}");
    assert!(
        error
            .message
            .contains(&format!("already used during expansion: {name}")),
        "{source}: {error:?}"
    );
}

#[test]
fn definitions_cannot_rebind_their_own_undeferred_keywords() {
    violation("(let () (define define 17) (list define))", "define");
    violation(
        "(let () (define-syntax define-syntax (syntax-rules () ((_) 42))) 42)",
        "define-syntax",
    );
}

#[test]
fn used_definition_macros_keep_their_binding() {
    violation(
        "(let-syntax ((def0 (syntax-rules () ((_ x) (define x 0))))) (let ((z 3)) (def0 z) (define def0 list) (list z)))",
        "def0",
    );
}

#[test]
fn transformer_free_references_protect_the_definition_region() {
    violation(
        "(let () (define-syntax foo (lambda (e) (+ 1 2))) (define + 2) (foo))",
        "+",
    );
    violation(
        "(let () (define-syntax m (lambda (e) (syntax 42))) (define lambda list) (m))",
        "lambda",
    );
}

#[test]
fn spliced_definition_syntax_keeps_binding_dependencies() {
    violation(
        "(let () (begin (define x 1)) (define begin list) x)",
        "begin",
    );
    violation(
        "(let () (define-syntax m (syntax-rules () ((_) 42))) (define syntax-rules list) (m))",
        "syntax-rules",
    );
}

#[test]
fn comparisons_during_definition_expansion_are_undeferred() {
    violation(
        "(let () (define-syntax def (syntax-rules (lit) ((_ lit) (define x 1)) ((_ other) (define x 2)))) (def lit) (define lit 42) 0)",
        "lit",
    );
    violation(
        "(let () (define-syntax def (lambda (stx) (syntax-case stx () ((_ name) (if (free-identifier=? #'name #'+) #'(define x 1) #'(define x 2)))))) (def +) (define + 42) 0)",
        "+",
    );
}

#[test]
fn record_and_enumeration_bindings_cannot_replace_used_keywords() {
    violation(
        "(let-syntax ((def (syntax-rules () ((_ x) (define x 1))))) (let () (def x) (define-record-type def (fields)) x))",
        "def",
    );
    violation(
        "(let-syntax ((def (syntax-rules () ((_ x) (define x 1))))) (let () (def x) (define-enumeration def (red) colors) x))",
        "def",
    );
    violation(
        "(let () (define-record-type item (fields)) (define fields list) 42)",
        "fields",
    );
}

#[test]
fn rejected_compilation_does_not_pollute_later_evaluations() {
    let mut vm = Vm::default();
    assert!(
        vm.eval_named(
            "bad.ss",
            "(import (rnrs)) (let () (define define 17) (list define))"
        )
        .is_err()
    );
    assert_eq!(
        vm.eval_named("good.ss", "(import (rnrs)) (+ 40 2)")
            .unwrap()
            .values,
        ["42"]
    );
}

#[test]
fn literal_identity_follows_its_definition_region_but_ignores_use_site_shadows() {
    for source in [
        "(let () (define-syntax m (syntax-rules (lit) ((_ lit) 42) ((_ other) 0))) (define lit 1) (m lit))",
        "(let ((lit 1)) (let-syntax ((m (syntax-rules (lit) ((_ lit) 0) ((_ other) 42)))) (let ((lit 2)) (m lit))))",
    ] {
        assert_eq!(
            Vm::default()
                .eval(&format!("(import (rnrs)) {source}"))
                .unwrap()
                .values,
            ["42"]
        );
    }
}
