use parrot_scheme_rust::SourceIdentity;
use parrot_scheme_rust_cli::language_document::LanguageDocument;

fn doc(source: &str) -> LanguageDocument {
    LanguageDocument::new("file:///test.ss", 7, source)
}

#[test]
fn completion_keeps_scope_order_shadowing_and_redefined_slots() {
    let source = "(define z 0) (define a 1) (define z 2) (let ((y 3) (a 4)) (list y z a))";
    let document = doc(source);
    let visible = document.visible(at(source, "list y"));
    assert_eq!(
        visible.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(),
        ["y", "a", "z"]
    );
    assert_eq!(
        visible[1].declaration.start_byte,
        source.find("a 4").unwrap()
    );
    assert_eq!(
        visible[2].declaration.start_byte,
        source.find("z 2").unwrap()
    );
}

#[test]
fn completion_prefix_uses_the_editor_whitespace_rules() {
    for (separator, split) in [
        (' ', true),
        ('\u{3000}', true),
        ('\u{2007}', false),
        ('\u{202f}', false),
        ('\u{00a0}', false),
        ('\u{85}', false),
    ] {
        let text = format!("x{separator}name");
        let document = doc(&text);
        assert_eq!(
            document.prefix(text.encode_utf16().count()),
            if split { "name" } else { &text }
        );
    }
}

#[test]
fn utf16_positions_round_trip_across_surrogate_pairs_and_each_line_ending() {
    let source = "a😀\r\n\r雪\n𐐀";
    let document = doc(source);
    for (line, character, unit) in [
        (0, 0, 0),
        (0, 1, 1),
        (0, 3, 3),
        (1, 0, 5),
        (2, 0, 6),
        (2, 1, 7),
        (3, 0, 8),
        (3, 2, 10),
    ] {
        assert_eq!(document.offset(line, character), Ok(unit));
        let point = document.position(unit);
        assert_eq!((point.line, point.character), (line, character));
    }
    for (line, character) in [(0, 2), (0, 4), (1, 1), (2, 2), (3, 1), (3, 3), (4, 0)] {
        assert!(document.offset(line, character).is_err());
    }
}
fn at(source: &str, text: &str) -> usize {
    source[..source.find(text).unwrap()].encode_utf16().count()
}
fn target(source: &str, use_text: &str, declaration: &str) {
    let document = doc(source);
    assert!(
        document.diagnostics.is_empty(),
        "{:?}",
        document.diagnostics
    );
    let binding = document
        .reference(at(source, use_text))
        .unwrap()
        .target
        .unwrap();
    assert_eq!(
        document.utf16(document.declarations[binding].declaration.start_byte),
        at(source, declaration)
    );
}

#[test]
fn lambda_shadowing_and_forward_internal_definitions() {
    let source = "(define x 1) (lambda (x) (define (f) x) (f)) x";
    target(source, "x) (f)", "x) (define");
    target(source, "f)) x", "f) x");
    let document = doc(source);
    let binding = document
        .reference(source.len() - 1)
        .unwrap()
        .target
        .unwrap();
    assert_eq!(
        document.declarations[binding].declaration.start_byte,
        source.find("x 1").unwrap()
    );
}
#[test]
fn parallel_let_initializer_and_body_scopes() {
    let source = "(define x 1) (let ((x x) (y x)) (+ x y))";
    target(source, "x) (y", "x 1");
    target(source, "x)) (+", "x 1");
    target(source, "x y))", "x x");
}
#[test]
fn sequential_let_shadows_one_binding_at_a_time() {
    let source = "(define x 1) (let* ((x x) (x (+ x 1))) x)";
    target(source, "x) (x", "x 1");
    target(source, "x 1)))", "x x");
    let document = doc(source);
    let binding = document
        .reference(source.len() - 2)
        .unwrap()
        .target
        .unwrap();
    assert_eq!(
        document.declarations[binding].declaration.start_byte,
        source.find("x (+").unwrap()
    );
}
#[test]
fn recursive_bindings_visible_in_initializers() {
    target("(letrec ((f (lambda () (f)))) (f))", "f))))", "f (lambda");
    target(
        "(letrec* ((f (lambda () (g))) (g (lambda () (f)))) (g))",
        "g)))",
        "g (lambda",
    );
}
#[test]
fn multiple_values_and_rest_formals_are_bindings() {
    target(
        "(let-values (((x . rest) (values 1 2))) rest)",
        "rest)",
        "rest) (values",
    );
    target("(lambda (x . rest) (car rest))", "rest))", "rest) (car");
    target("(case-lambda ((x) x) ((x y) y))", "y))", "y) y");
}
#[test]
fn named_let_and_do_initializer_scopes() {
    target(
        "(define x 1) (let loop ((x x)) (loop x))",
        "x)) (loop",
        "x 1",
    );
    target("(let loop ((x 1)) (loop x))", "loop x", "loop ((");
    target(
        "(define x 1) (do ((x x (+ x 1))) ((= x 4) x))",
        "x (+",
        "x 1",
    );
    target("(do ((x 1 (+ x 1))) ((= x 4) x))", "x 1)))", "x 1 (+");
}
#[test]
fn quoted_data_and_macro_operands_are_not_runtime_bindings() {
    let source = "(define x 1) '(define y x) (define-syntax m (syntax-rules () ((_ x) x))) (m x)";
    let document = doc(source);
    assert!(
        document
            .reference(at(source, "x) (define-syntax"))
            .is_none()
    );
    assert!(document.reference(source.len() - 2).is_none());
    assert!(!document.declarations.iter().any(|b| b.name == "y"));
}
#[test]
fn quasiquote_indexes_only_active_unquotes_including_vectors() {
    let source = "(define x 1) `#(x ,x `(,x ,,x))";
    let document = doc(source);
    assert!(document.reference(at(source, "x ,")).is_none());
    assert!(document.reference(at(source, "x `")).is_some());
    assert!(document.reference(at(source, "x ,,")).is_none());
    assert!(document.reference(source.rfind('x').unwrap()).is_some());
}
#[test]
fn library_bodies_have_separate_scopes() {
    target(
        "(library (x) (export f) (import (rnrs)) (define f 42) (+ f 0))",
        "f 0)",
        "f 42",
    );
}
#[test]
fn utf8_spans_map_to_utf16_without_unicode_line_separator_confusion() {
    let source = ";\u{1f600}\r\n(define 中文 42) 中文\u{2028}中文";
    let document = doc(source);
    assert!(document.diagnostics.is_empty());
    let offset = source[..source.rfind("中文").unwrap()]
        .encode_utf16()
        .count();
    assert!(document.reference(offset).unwrap().target.is_some());
    assert_eq!(document.position(offset).line, 1);
    assert_eq!(
        document.position(offset).character,
        offset - at(source, "(")
    );
    assert_eq!(
        document.sha256,
        Some(SourceIdentity::text(&document.uri, source).sha256)
    );
}
#[test]
fn reader_diagnostics_bind_exact_source_revision() {
    let document = doc(";\u{1f600}\n(define 中文 1]\n");
    assert_eq!(document.diagnostics.len(), 1);
    assert_eq!(document.diagnostics[0].source_sha256, document.sha256);
    assert_eq!(document.diagnostics[0].version, 7);
}
#[test]
fn invalid_surrogates_have_no_replacement_encoded_hash() {
    let document = LanguageDocument::from_utf16("file:///test.ss", 7, &[0xd800]);
    assert!(document.sha256.is_none());
    assert_eq!(document.diagnostics.len(), 1);
    assert!(document.diagnostics[0].source_encoding_invalid);
    assert!(doc(";\u{1f600}").offset(0, 2).is_err());
}
#[test]
fn completion_visibility_respects_initializer_and_shadowing() {
    let source = "(define outer 1) (let ((inner outer)) inner)";
    let document = doc(source);
    assert!(
        !document
            .visible(at(source, "outer))"))
            .iter()
            .any(|b| b.name == "inner")
    );
    assert!(
        document
            .visible(source.rfind("inner").unwrap())
            .iter()
            .any(|b| b.name == "inner")
    );
}
#[test]
fn case_keys_are_literal_and_guard_scope_is_clause_only() {
    let source = "(define x 1) (case x ((x) x))";
    let document = doc(source);
    assert!(document.reference(at(source, "x) x")).is_none());
    assert!(
        document
            .reference(source.rfind('x').unwrap())
            .unwrap()
            .target
            .is_some()
    );
    target("(guard (c ((condition? c) c)) (+ 40 2))", "c) c", "c ((");
}
#[test]
fn index_budget_emits_versioned_diagnostic_without_partial_references() {
    let document = LanguageDocument::with_node_limit("file:///limited", 8, "(define x 42) x", 2);
    assert_eq!(document.indexed_nodes, 0);
    assert!(document.references.is_empty());
    assert_eq!(document.diagnostics[0].code, "tool-index-limit");
    assert_eq!(document.diagnostics[0].source_sha256, document.sha256);
}
