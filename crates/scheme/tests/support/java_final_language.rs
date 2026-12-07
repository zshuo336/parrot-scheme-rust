use parrot_scheme_rust::{Engine, EngineConfig, ErrorKind, NativeFunction, NativeLibrary, Vm};
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};
fn eval(text: &str) -> Vec<String> {
    Vm::default()
        .eval(&format!("(import (rnrs) (rnrs eval)) {text}"))
        .unwrap()
        .values
}
fn generated(expression: &str) -> String {
    format!(
        "(let () (define-syntax build (lambda (stx) (let-syntax ((x (identifier-syntax 1))) (let ((a #'x)) (let-syntax ((x (identifier-syntax 2))) (with-syntax ((p a) (q #'x)) #'(... {expression}))))))) (build))"
    )
}
fn syntax(expression: &str) {
    assert_eq!(
        eval(&format!(
            "(guard (c ((syntax-violation? c) #t) (else #f)) (eval '{} (environment '(rnrs))) #f)",
            generated(expression)
        )),
        ["#t"]
    );
}
#[test]
fn pattern_identity_in_both_syntax_rules_paths() {
    for indirect in [false, true] {
        let wrap = |s: &str| {
            if indirect {
                format!("(let () {s})")
            } else {
                s.into()
            }
        };
        syntax(&format!(
            "(let-syntax ((test {})) (test 1 2))",
            wrap("(syntax-rules () ((_ p q) 'wrong))")
        ));
        assert_eq!(
            eval(&generated(&format!(
                "(let-syntax ((test {})) (test 42))",
                wrap("(syntax-rules () ((_ p) q))")
            ))),
            ["42"]
        );
        assert_eq!(
            eval(&generated(&format!(
                "(let-syntax ((test {})) (list (test ()) (test ((1 2) () (3)))))",
                wrap("(syntax-rules () ((_ ((p ...) ...)) '((q ...) ...)))")
            ))),
            ["(() ((1 2) () (3)))"]
        );
        assert_eq!(
            eval(&format!(
                "(let-syntax ((build (syntax-rules () ((_ p) (let-syntax ((test {})) (test 1 2)))))) (build x))",
                wrap("(syntax-rules () ((_ p x) (list p x)))")
            )),
            ["(1 2)"]
        );
    }
}
#[test]
fn ordinary_pattern_reference_reports_precise_message() {
    let error = Vm::default()
        .eval(&format!(
            "(import (rnrs)) {}",
            generated("(syntax-case '42 () (p q))")
        ))
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Compile);
    assert!(
        error
            .message
            .contains("Pattern variable outside a syntax template"),
        "{error}"
    );
}
#[test]
fn macro_literals_in_direct_and_computed_rules() {
    for indirect in [false, true] {
        let wrap = |s: &str| {
            if indirect {
                format!("(let () {s})")
            } else {
                s.into()
            }
        };
        assert_eq!(
            eval(&format!(
                "(define-syntax m {}) (list (m tag) (m other))",
                wrap("(syntax-rules (tag tag) ((_ tag) 'yes) ((_ x) 'no))")
            )),
            ["(yes no)"]
        );
        let inner = wrap("(syntax-rules (x) ((_ p) 'variable) ((_ x) 'literal))");
        assert_eq!(
            eval(&format!(
                "(let ((x 1)) (let-syntax ((make (syntax-rules () ((_ p) (let-syntax ((m {inner})) (list (m 9) (m x))))))) (let ((x 2)) (make x))))"
            )),
            ["(variable variable)"]
        );
        let inner = wrap("(syntax-rules (x p) ((_ p) 'input) ((_ x) 'introduced) ((_ y) 'other))");
        assert_eq!(
            eval(&format!(
                "(let ((x 1)) (let-syntax ((make (syntax-rules () ((_ p) (let-syntax ((m {inner})) (list (m p) (m x) (m 9))))))) (let ((x 2)) (make x))))"
            )),
            ["(input introduced other)"]
        );
    }
}
#[test]
fn generated_definition_region_preserves_tail_multivalues() {
    let source = generated("(let loop ((p 10000)) (if (= q 0) (values 42 43) (loop (- q 1))))");
    let result = Vm::default()
        .eval(&format!("(import (rnrs)) {source}"))
        .unwrap();
    assert_eq!(result.values, ["42", "43"]);
    assert!(result.statistics.max_frames <= 2, "{:?}", result.statistics);
}
#[test]
fn rejected_interaction_capacity_preserves_old_bindings() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    session.evaluate("define.ss", "(define n 40)").unwrap();
    let error = session
        .evaluate("rejected.ss", "(make-vector 1048576)")
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Unsupported);
    assert_eq!(
        session.evaluate("reuse.ss", "(+ n 2)").unwrap().values,
        ["42"]
    );
}

#[test]
fn resource_failure_preserves_the_exact_active_source_revision_and_no_ambient_budget() {
    let source = "(import (rnrs)) (let loop () (make-bytevector 65536) (loop))";
    let mut engine = Engine::new(EngineConfig {
        limits: parrot_scheme_rust::Limits {
            resources: parrot_scheme_rust::ResourceLimits {
                allocation_bytes: 2 << 20,
                source_bytes: 1 << 20,
                snapshot_bytes: 1 << 20,
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    });
    let error = engine
        .evaluate_named("resource-test.ss", source)
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Resource);
    let span = error.span.unwrap();
    assert_eq!(
        span.source.as_ref().unwrap().sha256,
        parrot_scheme_rust::SourceIdentity::text("resource-test.ss", source).sha256
    );
    assert_eq!(span.name, "resource-test.ss");
    let mut independent = Vm::default();
    assert_eq!(
        independent.resources(),
        parrot_scheme_rust::ResourceUsage::default()
    );
    assert_eq!(independent.eval("42").unwrap().values, ["42"]);
    assert_eq!(engine.evaluate("42").unwrap().values, ["42"]);
}
#[test]
fn enumeration_error_codes_cover_every_unused_form() {
    for form in [
        "(if #f (colors missing) 42)",
        "(lambda () (color missing))",
        "(lambda () (colors red 1))",
        "(color)",
        "(color red blue)",
        "(colors . red)",
        "color",
        "colors",
    ] {
        let error = Vm::default()
            .eval(&format!(
                "(import (rnrs)) (define-enumeration color (red blue) colors) {form}"
            ))
            .unwrap_err();
        assert_eq!(
            error.kind,
            if form == "color" || form == "colors" {
                ErrorKind::Compile
            } else {
                ErrorKind::Syntax
            },
            "{form}: {error}"
        );
    }
}
#[test]
fn native_library_lookup_respects_component_boundaries() {
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let native = NativeLibrary::new(
        "parrot device",
        vec![1],
        BTreeMap::from([(
            "n".into(),
            NativeFunction::new(0, 0, move |context, _| {
                count.fetch_add(1, Ordering::SeqCst);
                Ok(vec![context.integer(9)?])
            })
            .unwrap(),
        )]),
    )
    .unwrap();
    let mut engine = Engine::new(EngineConfig {
        native_libraries: vec![native],
        ..Default::default()
    });
    assert_eq!(engine.evaluate("(library (parrot\\x20;device) (export n) (import (rnrs)) (define n 42)) (import (rnrs) (prefix (parrot\\x20;device) s:) (prefix (parrot device) n:)) (list s:n (n:n))").unwrap().values,["(42 9)"]);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        engine
            .evaluate("(import (parrot\\x20;device)) (n)")
            .unwrap_err()
            .kind,
        ErrorKind::Library
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn retained_bindings_preserve_each_public_contract_and_reject_imported_declarations() {
    let macro_for = |output: &str| {
        format!(
            "(define-syntax m (let ((saved #f)) (lambda (stx) (syntax-case stx () ((_ id) (if saved (with-syntax ((old saved)) #' {output}) (begin (set! saved #'id) #'0))))))) "
        )
    };
    for (output, context, expected) in [
        ("(let ((old 42)) id)", "(m x) (m x)", "42"),
        ("(let ((id 42)) old)", "(m x) (m x)", "42"),
        ("old", "(m x) (let ((x 99)) (m x))", "42"),
        (
            "(let-syntax ((old (identifier-syntax 42))) id)",
            "(m x) (m x)",
            "42",
        ),
        (
            "(let () (define-record-type (old make-r r?) (fields)) (eq? (record-type-descriptor old) (record-type-descriptor id)))",
            "(m x) (m x)",
            "#t",
        ),
    ] {
        let initial = if output == "old" { 42 } else { 99 };
        assert_eq!(
            eval(&format!(
                "(let ((x {initial})) {} {context})",
                macro_for(output)
            )),
            [expected]
        );
    }
    for declaration in [
        "(define old 42)",
        "(define (old) 42)",
        "(define-syntax old (identifier-syntax 42))",
        "(define-record-type (old make-r r?) (fields))",
        "(define-enumeration old (red) colors)",
    ] {
        let source = format!(
            "(import (rnrs)) {} (m list) (m list)",
            macro_for(&format!("(begin {declaration})"))
        );
        let error = Vm::default().eval(&source).unwrap_err();
        assert!(
            matches!(error.kind, ErrorKind::Compile | ErrorKind::Syntax),
            "{declaration}: {error}"
        );
    }
    assert_eq!(
        eval(&format!(
            "(let ((x 99)) {} (define-syntax introduce (syntax-rules () ((_) (m x)))) (m x) (introduce))",
            macro_for("(let ((old 42)) id)")
        )),
        ["99"]
    );
}
