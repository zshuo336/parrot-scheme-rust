use parrot_scheme_rust::{
    Cancellation, CompilationInspector, Engine, ErrorKind, Limits, ResourceLimits,
};
use std::collections::BTreeMap;
fn inspect(source: &str) -> parrot_scheme_rust::Result<parrot_scheme_rust::Inspection> {
    CompilationInspector::inspect(
        "inspect.ss",
        source,
        &BTreeMap::new(),
        Limits {
            instructions: 100000,
            ..Default::default()
        },
        Cancellation::default(),
    )
}
#[test]
fn malformed_binary_transformer_output_uses_utf8_replacement() {
    for (bytes, expected) in [
        ("255", "\u{fffd}"),
        ("237 160 128", "\u{fffd}"),
        ("237 160", ""),
        ("224 128 128", "\u{fffd}\u{fffd}\u{fffd}"),
        ("226 130 65", "\u{fffd}A"),
        ("240 159 152 128", "\u{1f600}"),
        ("244 144 128 128", "\u{fffd}\u{fffd}\u{fffd}\u{fffd}"),
        ("237 160 65", "\u{fffd}A"),
    ] {
        let source = format!(
            "(import (for (rnrs) run expand)) (define-syntax m (lambda (s) (put-bytevector (standard-output-port) #vu8({bytes})) #'42)) (display \"must-not-run\") (m)"
        );
        assert_eq!(
            inspect(&source).unwrap().transformer_output,
            expected,
            "{bytes}"
        );
    }
}
#[test]
fn records_real_nested_expansions_without_running_program_body() {
    let source = "(import (rnrs)) (define-syntax a (syntax-rules () ((_ x) (b x)))) (define-syntax b (syntax-rules () ((_ x) (+ x 1)))) (display \"must-not-run\") (a 41)";
    let result = inspect(source).unwrap();
    assert_eq!(
        result
            .steps()
            .iter()
            .map(|step| step.keyword.as_str())
            .collect::<Vec<_>>(),
        ["a", "b"]
    );
    assert_eq!(result.steps()[0].input, "(a 41)");
    assert_eq!(result.steps()[1].output, "(+ 41 1)");
    assert_eq!(result.transformer_output, "");
    assert!(!result.truncated);
    assert_eq!(
        result.source_sha256,
        parrot_scheme_rust::SourceIdentity::text("inspect.ss", source).sha256
    );
}
#[test]
fn preserves_introduction_identity_and_source_revision() {
    let result =
        inspect("(define-syntax m (syntax-rules () ((_ x) (let ((tmp x)) tmp)))) (m 1) (m 2)")
            .unwrap();
    let one = &result.steps()[0];
    let two = &result.steps()[1];
    let first = one
        .identifiers()
        .iter()
        .find(|id| id.name == "tmp")
        .unwrap()
        .binding_identity;
    let second = two
        .identifiers()
        .iter()
        .find(|id| id.name == "tmp")
        .unwrap()
        .binding_identity;
    assert_ne!(first, second);
    assert!(
        one.identifiers()
            .iter()
            .filter(|id| id.name == "tmp")
            .all(|id| id.binding_identity == first)
    );
    assert_eq!(
        one.invocation
            .as_ref()
            .unwrap()
            .source
            .as_ref()
            .unwrap()
            .sha256,
        result.source_sha256
    );
    assert_eq!(one.definition.as_ref().unwrap().name, "inspect.ss");
}
#[test]
fn procedure_transformers_execute_only_in_explicit_compilation() {
    let result = inspect(
        "(import (rnrs)) (define-syntax m (lambda (stx) (display \"compile-time\") #'42)) (m)",
    )
    .unwrap();
    assert_eq!(result.transformer_output, "compile-time");
    assert_eq!(result.steps()[0].output, "42");
}
#[test]
fn explicit_libraries_and_identifier_assignment_use_same_expander() {
    let result=CompilationInspector::inspect("main.ss","(import (rnrs) (x)) (define state 0) (define-syntax m (identifier-syntax (_ state) ((set! _ x) (set! state x)))) (set! m (inc 41)) m",&BTreeMap::from([("x.sls".into(),"(library (x) (export inc) (import (rnrs)) (define-syntax inc (syntax-rules () ((_ x) (+ x 1)))))".into())]),Limits::default(),Cancellation::default()).unwrap();
    assert!(
        result
            .steps()
            .iter()
            .any(|step| step.input == "(set! m (inc 41))")
    );
    assert!(result.steps().iter().any(|step| step.keyword == "inc"));
}
#[test]
fn malformed_and_cancelled_compilation_do_not_poison_following_inspections() {
    assert!(inspect("(define-syntax x (syntax-rules () ((_ a) (a ...))))").is_err());
    let cancellation = Cancellation::default();
    cancellation.cancel();
    let error =
        CompilationInspector::inspect("x", "42", &BTreeMap::new(), Limits::default(), cancellation)
            .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Cancelled);
    assert!(inspect("42").unwrap().steps().is_empty());
    assert_eq!(
        Engine::default()
            .evaluate_named("normal.ss", "(+ 40 2)")
            .unwrap()
            .values,
        ["42"]
    );
}
#[test]
fn truncated_transformer_output_is_bounded_without_running_body() {
    let result=CompilationInspector::inspect("inspect.ss","(import (rnrs)) (define-syntax m (lambda (x) (do ((i 0 (+ i 1))) ((= i 3)) (display (make-string 500000 #\\a))) #'42)) (m)",&BTreeMap::new(),Limits::default(),Cancellation::default()).unwrap();
    assert!(result.truncated);
    assert_eq!(result.transformer_output.len(), 1_048_576);
    assert!(result.steps().is_empty());
}
#[test]
fn resource_failure_is_not_swallowed_and_owner_is_reusable() {
    let limits = Limits {
        resources: ResourceLimits {
            allocation_bytes: 1024,
            source_bytes: 1024,
            snapshot_bytes: 0,
            ..Default::default()
        },
        ..Default::default()
    };
    let error =
        CompilationInspector::inspect("x", "42", &BTreeMap::new(), limits, Cancellation::default())
            .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Resource);
    assert!(inspect("42").is_ok());
}
#[test]
fn disassembly_visits_nested_closures_and_libraries_without_initializers() {
    let result=CompilationInspector::disassemble("main.ss","(import (rnrs) (x)) (define (outer x) (lambda (y) (+ x y))) (display \"body-must-not-run\") (f 2)",&BTreeMap::from([("x.sls".into(),"(library (x) (export f) (import (rnrs)) (define (f x) x) (display \"init-must-not-run\"))".into())]),Limits::default(),Cancellation::default()).unwrap();
    assert_eq!(result.transformer_output, "");
    assert!(!result.truncated);
    assert!(
        result
            .bytecode()
            .iter()
            .any(|line| line.contains("depth=1")),
        "{:?}",
        result.bytecode()
    );
    assert!(
        result
            .bytecode()
            .iter()
            .any(|line| line.contains("x.sls") && line.contains("@sha256:"))
    );
    assert!(
        result
            .bytecode()
            .iter()
            .any(|line| line.contains("main.ss") && line.contains(&result.source_sha256))
    );
    assert!(inspect("42").unwrap().bytecode().is_empty());
}
