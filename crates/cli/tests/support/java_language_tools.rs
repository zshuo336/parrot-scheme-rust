use super::{Directory, Streams};
use std::sync::Arc;
fn run(status: i32, args: &[&str]) -> String {
    let streams = Arc::<Streams>::default();
    assert_eq!(streams.run(args), status, "{}", streams.errors());
    streams.output()
}
#[test]
fn real_macro_expansion_supports_libraries_without_running_body() {
    let d = Directory::new();
    let library=d.file("m.sls","(library (m) (export inc) (import (rnrs)) (define-syntax inc (syntax-rules () ((_ n) (+ n 1)))))");
    let source = d.file(
        "a.ss",
        "(import (rnrs) (m)) (display \"body-must-not-run\") (inc 41)",
    );
    let observed = run(0, &["--macroexpand", "--library", &library, &source]);
    let json: serde_json::Value = serde_json::from_str(&observed).unwrap();
    assert_eq!(json["transformerOutput"], "");
    assert_eq!(json["steps"][0]["output"], "(+ 41 1)");
    assert_eq!(json["steps"][0]["definition"]["name"], library);
    assert!(!run(0, &["--check", "--library", &library, &source]).contains("body-must-not-run"));
}
#[test]
fn tools_reject_program_arguments_and_conflicting_modes() {
    let d = Directory::new();
    let source = d.file("a.ss", "42");
    run(2, &["--format", "--check", &source]);
    run(2, &["--format", &source, "extra"]);
    run(2, &["--check", "--repl"]);
    run(2, &["--lsp", &source]);
}
#[test]
fn compile_errors_and_bounded_macro_loops_return_failure() {
    let d = Directory::new();
    let source = d.file(
        "a.ss",
        "(define-syntax m (syntax-rules () ((_ x) (m x)))) (m 1)",
    );
    run(1, &["--check", "--work-budget", "20000", &source]);
    let source = d.file("a.ss", "(define 42)");
    run(1, &["--macroexpand", &source]);
}
#[test]
fn standalone_disassembly_and_instruction_contract_use_real_vm() {
    let d = Directory::new();
    let source = d.file(
        "code.ss",
        "(import (rnrs)) (define (f x) (+ x 1)) (display \"do-not-execute\") (f 41)",
    );
    let listing = run(0, &["--disassemble", &source]);
    assert!(listing.contains("TAILCALL"));
    assert!(listing.contains("@sha256:"));
    assert!(listing.contains("arity=1"));
    assert!(!listing.starts_with("do-not-execute"));
    let contract: serde_json::Value =
        serde_json::from_str(&run(0, &["--instructions-json"])).unwrap();
    assert_eq!(contract["version"], 1);
    assert_eq!(contract["externalBytecodeLoading"], false);
    assert_eq!(
        contract["instructions"].as_array().unwrap().len(),
        parrot_scheme_rust::instruction_set().len()
    );
    assert_eq!(contract["instructions"].as_array().unwrap().len(), 24);
    run(2, &["--disassemble", "--check", &source]);
    run(2, &["--instructions-json", &source]);
    run(2, &["--disassemble", &source, "extra"]);
}
#[test]
fn packaged_macro_expansion_runs_real_transformers_without_body() {
    let d = Directory::new();
    let source=d.file("macro.ss","(import (rnrs)) (define-syntax m (lambda (x) (display \"compile-time\") #'42)) (display \"body\") (m)");
    let out = super::language_server::process(&d, b"", &["--macroexpand", &source]);
    let result: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(result["transformerOutput"], "compile-time");
    assert_eq!(result["steps"][0]["output"], "42");
}
#[test]
fn packaged_disassembly_and_contract_run_outside_repository() {
    let d = Directory::new();
    let source = d.file(
        "code.ss",
        "(import (rnrs)) (define (f x) (lambda (y) (+ x y))) (display \"body\")",
    );
    let listing = String::from_utf8(super::language_server::process(
        &d,
        b"",
        &["--disassemble", &source],
    ))
    .unwrap();
    assert!(listing.contains("CLOSURE code #"));
    assert!(listing.contains("depth=1"));
    assert!(listing.contains("@sha256:"));
    assert!(!listing.starts_with("body"));
    let contract: serde_json::Value = serde_json::from_slice(&super::language_server::process(
        &d,
        b"",
        &["--instructions-json"],
    ))
    .unwrap();
    assert_eq!(contract["instructions"].as_array().unwrap().len(), 24);
    assert_eq!(
        contract["capabilityPolicy"],
        "dynamic-target-at-host-boundary"
    );
}
