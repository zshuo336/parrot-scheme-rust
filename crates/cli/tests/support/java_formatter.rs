use super::{Directory, Streams};
use parrot_scheme_rust::{ErrorKind, Vm};
use parrot_scheme_rust_cli::formatter::format_source;
use std::{fs, sync::Arc};

#[test]
fn formatting_and_check_format_never_modify_the_input_file() {
    let directory = Directory::new();
    let before = "(define (f x)\n(+ x 1))\n";
    let file = directory.file("a.ss", before);
    let streams = Arc::<Streams>::default();
    assert_eq!(streams.run(&["--format", &file]), 0);
    let after = streams.output();
    assert!(after.contains("\n  (+"));
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
    assert_eq!(Arc::<Streams>::default().run(&["--check-format", &file]), 1);
    fs::write(&file, after).unwrap();
    assert_eq!(Arc::<Streams>::default().run(&["--check-format", &file]), 0);
}

#[test]
fn formatting_rejects_conflicts_missing_sources_and_program_arguments() {
    let directory = Directory::new();
    let file = directory.file("a.ss", "(display 'unexecuted)");
    for args in [
        vec!["--format", "--check-format", &file],
        vec!["--format", &file, "extra"],
        vec!["--format", "--repl", &file],
        vec!["--format"],
        vec!["--format", "-e", "42"],
    ] {
        let streams = Arc::<Streams>::default();
        assert_eq!(streams.run(&args), 2, "{args:?}");
        assert_eq!(streams.output(), "");
    }
}

#[test]
fn indentation_and_idempotence_preserve_nested_form_tokens() {
    let source = "(define (f x)\n(+ x\n1))\n";
    let expected = "(define (f x)\n  (+ x\n    1))\n";
    assert_eq!(format_source("x", source).unwrap(), expected);
    assert_eq!(format_source("x", expected).unwrap(), expected);
}

#[test]
fn character_followed_by_unicode_space_preserves_jvm_comment_scanning() {
    for space in [
        ' ', '\t', '\u{a0}', '\u{1680}', '\u{2007}', '\u{202f}', '\u{3000}',
    ] {
        for newline in ["\n", "\r", "\r\n", "\u{85}", "\r\u{85}", "\u{2028}"] {
            let source = format!(
                "(list #\\a{space}#| (comment{newline}         untouched{newline}|#{newline}1){newline}"
            );
            let expected = if matches!(space, '\u{a0}' | '\u{2007}' | '\u{202f}') {
                format!(
                    "(list #\\a{space}#| (comment{newline}    untouched{newline}    |#{newline}    1){newline}"
                )
            } else {
                format!(
                    "(list #\\a{space}#| (comment{newline}         untouched{newline}|#{newline}  1){newline}"
                )
            };
            let formatted = format_source("unicode.ss", &source).unwrap();
            assert_eq!(formatted, expected, "{space:?} {newline:?}");
            assert_eq!(format_source("unicode.ss", &formatted).unwrap(), formatted);
            assert_eq!(
                Vm::default().eval(&source).unwrap().values,
                Vm::default().eval(&formatted).unwrap().values
            );
        }
    }
}

#[test]
fn strings_comments_characters_and_physical_newlines_are_preserved() {
    let source = "(list #\\( #\\) #\\; #\\\"\r\n\"line\n  literal\" ; )\r\n#| comment (\n untouched |#\n#;(ignored\n1)\n[1\n2])\n";
    let formatted = format_source("x", source).unwrap();
    for literal in [
        "\"line\n  literal\"",
        "; )\r\n",
        " untouched |#",
        "#\\( #\\) #\\; #\\\"\r\n",
    ] {
        assert!(formatted.contains(literal), "{literal:?}: {formatted:?}");
    }
    assert_eq!(format_source("x", &formatted).unwrap(), formatted);
}

#[test]
fn malformed_input_returns_no_edit() {
    assert_eq!(
        format_source("x", "(1]").unwrap_err().kind,
        ErrorKind::Reader
    );
}

#[test]
fn unicode_line_endings_and_escaped_continuations_preserve_values() {
    let source = "(list ; comment\u{85}(quote a)\u{2028}\"first\\\r\u{85}   second\"\n\"literal\u{2028}  keep\")";
    let formatted = format_source("x", source).unwrap();
    assert_eq!(
        Vm::default().eval(source).unwrap().values,
        Vm::default().eval(&formatted).unwrap().values
    );
    assert_eq!(format_source("x", &formatted).unwrap(), formatted);
    assert!(formatted.contains("first\\\r\u{85}   second"));
}

#[test]
fn formatter_output_still_checks_intrinsic_source_bytes() {
    let error = format_source("whitespace.ss", &" ".repeat(1_048_577)).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Restriction);
    let source = format!(";{}\n", "中".repeat(400_000));
    let error = format_source("chinese.ss", &source).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Restriction);
}

#[test]
fn formatter_output_supplementary_byte_boundary() {
    let source = format!(";{}ab\n", "\u{1f600}".repeat(262_143));
    assert_eq!(source.len(), 1_048_576);
    assert_eq!(format_source("supplementary.ss", &source).unwrap(), source);
    let error = format_source("supplementary-over.ss", &(source + ";")).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Restriction);
    assert!(error.message.contains("Source exceeds byte limit"));
}

#[test]
fn formatter_output_reparse_checks_expanded_utf8_bytes() {
    let line = format!(";{}\n", "中".repeat(64));
    let source = format!(
        "{}{}{}",
        "(list\n".repeat(64),
        line.repeat(5_000),
        ")".repeat(64)
    );
    assert!(source.len() < 1_048_576);
    let error = format_source("expanded.ss", &source).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Restriction);
    assert!(error.message.contains("Source exceeds byte limit"));
}
