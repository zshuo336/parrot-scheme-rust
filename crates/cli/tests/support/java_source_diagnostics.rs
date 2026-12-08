use super::{Directory, Streams};
use std::{
    io::Cursor,
    sync::{Arc, Mutex},
};
fn input(text: &str) -> Arc<Streams> {
    Arc::new(Streams {
        input: Mutex::new(Cursor::new(text.as_bytes().to_vec())),
        ..Default::default()
    })
}
#[test]
fn live_closure_source_remains_after_more_than_256_inputs() {
    let streams = input(&format!(
        "(define (f x) (+ x 1))\n{}:break f\n(f 41)\n:istep\n:source\n:continue\n",
        "(values)\n".repeat(260)
    ));
    assert_eq!(streams.run(&["--no-prompt"]), 0, "{}", streams.errors());
    assert!(
        streams.output().contains("> 1 (define (f x) (+ x 1))"),
        "{}",
        streams.output()
    );
    assert!(streams.output().ends_with("42\n"));
    assert_eq!(streams.errors(), "");
}
#[test]
fn reset_does_not_hide_macro_defining_library_source() {
    let d = Directory::new();
    let text = "(library (origin) (export fail) (import (rnrs)) (define-syntax fail (identifier-syntax (car 1))))";
    let library = d.file("origin.sls", text);
    let streams = input(":reset\n(import (origin))\nfail\n:source\n");
    assert_eq!(streams.run(&["--no-prompt", "--library", &library]), 1);
    assert!(
        streams.errors().contains("Expected pair"),
        "{}",
        streams.errors()
    );
    assert!(
        streams.output().contains(&format!("> 1 {text}")),
        "{}",
        streams.output()
    );
    assert!(!streams.errors().contains("此位置没有完整源码修订"));
}
#[test]
fn source_command_uses_all_reader_physical_line_endings() {
    let d = Directory::new();
    for ending in ["\n", "\r", "\r\n", "\u{85}", "\r\u{85}", "\u{2028}"] {
        let source = d.file(
            "line-endings.ss",
            format!("; before{ending}(define (f x){ending} (+ x 1))"),
        );
        let streams = input(&format!(
            ":load {source}\n:break f\n(f 41)\n:istep\n:source\n:continue\n"
        ));
        assert_eq!(streams.run(&["--no-prompt"]), 0, "{}", streams.errors());
        assert!(
            streams.output().contains("> 3  (+ x 1))"),
            "{}",
            streams.output()
        );
        assert!(streams.output().ends_with("42\n"));
        assert_eq!(streams.errors(), "");
    }
}
#[test]
fn macro_failures_show_expansion_sources_and_repl_can_inspect() {
    let definition = "(define-syntax bad (syntax-rules () ((_) (car 1))))";
    let streams = input(&format!(
        "{definition}\n(bad)\n:expansion\n:source\n(+ 1 2)\n"
    ));
    assert_eq!(streams.run(&["--no-prompt"]), 1);
    assert!(
        streams.errors().contains("Expected pair"),
        "{}",
        streams.errors()
    );
    assert!(
        streams
            .errors()
            .contains("展开 bad 调用 <repl-2>:1:1@sha256:"),
        "{}",
        streams.errors()
    );
    assert!(streams.errors().contains("定义 <repl-1>:1:"));
    assert!(
        streams
            .output()
            .contains("展开 bad 调用 <repl-2>:1:1@sha256:"),
        "{}",
        streams.output()
    );
    assert!(streams.output().contains(&format!("> 1 {definition}")));
    assert!(streams.output().ends_with("3\n"));
}
#[test]
fn batch_macro_errors_identify_library_definition_and_client_call() {
    let d = Directory::new();
    let library=d.file("origin.sls","(library (origin) (export fail) (import (rnrs)) (define-syntax fail (syntax-rules () ((_) (car 1)))))");
    let source = d.file("client.ss", "(import (rnrs) (origin)) (fail)");
    let streams = Arc::<Streams>::default();
    assert_eq!(streams.run(&["--library", &library, &source]), 1);
    let error = streams.errors();
    assert!(error.contains("Expected pair"));
    assert!(
        error.contains(&format!("展开 fail 调用 {source}:1:26@sha256:")),
        "{error}"
    );
    assert!(error.contains(&format!("定义 {library}:1:")), "{error}");
    assert_eq!(streams.output(), "");
}

#[test]
fn uncaught_scheme_conditions_have_the_jvm_command_line_diagnostic() {
    let dir = Directory::new();
    for body in [
        "(error #f \"condition body\")",
        "(assertion-violation #f \"condition body\")",
        "(raise 'raised)",
        "(raise-continuable 'raised)",
    ] {
        let file = dir.file("failure.ss", format!("#!r6rs\n(import (rnrs))\n{body}\n"));
        let streams = Arc::<Streams>::default();
        assert_eq!(streams.run(&[&file]), 1);
        assert!(streams.output().is_empty());
        assert_eq!(
            streams.errors().lines().next(),
            Some(format!("{file}:3:1 [uncaught] Unhandled Scheme exception").as_str())
        );
    }
}
