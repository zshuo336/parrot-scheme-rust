use super::{Directory, Streams};
use std::{
    io::Cursor,
    sync::{Arc, Mutex},
};
fn input(source: &str) -> Arc<Streams> {
    Arc::new(Streams {
        input: Mutex::new(Cursor::new(source.as_bytes().to_vec())),
        ..Default::default()
    })
}

#[test]
fn batch_errors_report_bounded_calls_and_exact_revisions_without_locals() {
    let d = Directory::new();
    let source=d.file("trace.ss","(import (rnrs))\n(define (leaf private) (car 1))\n(define (middle) (+ 1 (leaf \"do-not-print-this\")))\n(middle)\n");
    let streams = Arc::<Streams>::default();
    assert_eq!(streams.run(&[&source]), 1);
    let error = streams.errors();
    assert!(
        error.contains(&format!("源码 {source}:2:24@sha256:")),
        "{error}"
    );
    assert!(
        error.contains(&format!("调用 #0 leaf [body] {source}:2:24@sha256:")),
        "{error}"
    );
    assert!(
        error.contains(&format!("调用 #1 middle [body] {source}:3:23@sha256:")),
        "{error}"
    );
    assert!(!error.contains("do-not-print-this"));
    assert!(!error.contains("parrot.lang.scheme.Engine"));
}
#[test]
fn lexical_and_compile_errors_identify_source_revision() {
    let d = Directory::new();
    for text in ["(", "(if)"] {
        let source = d.file("invalid.ss", text);
        let streams = Arc::<Streams>::default();
        assert_eq!(streams.run(&[&source]), 1);
        let error = streams.errors();
        assert!(error.contains(&format!("源码 {source}:1:")), "{error}");
        let hash = parrot_scheme_rust::SourceIdentity::text(&source, text).sha256;
        assert!(error.contains(&format!("@sha256:{hash}")), "{error}");
        assert!(!error.contains("调用 #"));
    }
}
#[test]
fn compile_and_import_diagnostics_identify_the_original_reference() {
    let directory = Directory::new();
    for (program, line, column, diagnostic) in [
        (
            "(import (rnrs))\n(unknown-name)",
            2,
            2,
            "[compile] Unbound identifier: unknown-name",
        ),
        (
            "(import (rnrs)\n        (only (absent first) f))",
            2,
            15,
            "[library] No matching library: [absent, first]",
        ),
        (
            "(import (library (absent (4))))",
            1,
            18,
            "[library] No matching library: [absent]",
        ),
        (
            "(library (outer) (export)\n  (import (only (absent inner) f)))\n(import (outer))",
            2,
            17,
            "[library] No matching library: [absent, inner]",
        ),
    ] {
        let file = directory.file("diagnostic.ss", program);
        let streams = Arc::<Streams>::default();
        assert_eq!(streams.run(&[&file]), 1);
        let hash = parrot_scheme_rust::SourceIdentity::text(&file, program).sha256;
        let location = format!("{file}:{line}:{column}");
        assert_eq!(
            streams.errors(),
            format!("{location} {diagnostic}\n源码 {location}@sha256:{hash}\n")
        );
    }
}

#[test]
fn deep_error_diagnostics_are_bounded_and_repl_recovers() {
    let streams =
        input("(let recur ((n 1000)) (if (zero? n) (car 1) (+ 1 (recur (- n 1)))))\n42\n:quit\n");
    assert_eq!(streams.run(&["--no-prompt"]), 1);
    let error = streams.errors();
    assert!(error.contains("调用显示已截断"), "{error}");
    assert_eq!(
        error.lines().filter(|l| l.starts_with("调用 #")).count(),
        64
    );
    assert_eq!(streams.output(), "42\n");
}
#[test]
fn repl_completeness_cannot_bypass_work_budget_and_reset_recovers() {
    let streams = input(&format!(";{}\n:reset\n42\n:quit\n", "x".repeat(25000)));
    assert_eq!(streams.run(&["--no-prompt", "--work-budget", "20000"]), 1);
    assert!(streams.errors().contains("Work budget exhausted"));
    assert_eq!(streams.output(), "会话已重置\n42\n");
}
#[test]
fn instruction_budgets_apply_to_scripts_and_repl_preserving_arguments() {
    let d = Directory::new();
    let source = d.file("loop.ss", "(let loop () (loop))");
    let streams = Arc::<Streams>::default();
    assert_eq!(streams.run(&["--instruction-budget", "1000", &source]), 1);
    assert!(streams.errors().contains("Instruction budget exhausted"));
    let streams = input("(let loop () (loop))\n:quit\n");
    assert_eq!(
        streams.run(&["--no-prompt", "--instruction-budget", "1000"]),
        1
    );
    assert!(streams.errors().contains("Instruction budget exhausted"));
    let source = d.file("budget-args.ss", "(cdr (command-line))");
    let streams = Arc::<Streams>::default();
    assert_eq!(
        streams.run(&[
            "--instruction-budget",
            "10000",
            &source,
            "--instruction-budget",
            "7"
        ]),
        0
    );
    assert_eq!(streams.output(), "(\"--instruction-budget\" \"7\")\n");
}
#[test]
fn invalid_instruction_budgets_are_usage_errors() {
    let streams = Arc::<Streams>::default();
    for value in ["0", "-1", "bad", "9223372036854775808"] {
        assert_eq!(streams.run(&["--instruction-budget", value]), 2);
    }
    assert_eq!(streams.run(&["--instruction-budget"]), 2);
}
#[test]
fn work_budgets_apply_to_scripts_and_repl_preserving_arguments() {
    let d = Directory::new();
    let source = d.file("work.ss", "(let loop () (loop))");
    let streams = Arc::<Streams>::default();
    assert_eq!(streams.run(&["--work-budget", "20000", &source]), 1);
    assert!(streams.errors().contains("Work budget exhausted"));
    let streams = input("(let loop () (loop))\n:quit\n");
    assert_eq!(streams.run(&["--no-prompt", "--work-budget", "20000"]), 1);
    assert!(streams.errors().contains("Work budget exhausted"));
    let source = d.file("work-arguments.ss", "(cdr (command-line))");
    let streams = Arc::<Streams>::default();
    assert_eq!(
        streams.run(&["--work-budget", "100000", &source, "--work-budget", "7"]),
        0
    );
    assert_eq!(streams.output(), "(\"--work-budget\" \"7\")\n");
}
#[test]
fn invalid_work_budgets_are_usage_errors() {
    let streams = Arc::<Streams>::default();
    for value in ["0", "-1", "bad", "9223372036854775808"] {
        assert_eq!(streams.run(&["--work-budget", value]), 2);
    }
    assert_eq!(streams.run(&["--work-budget"]), 2);
}
