use parrot_scheme_rust::{
    Cancellation, Datum, DatumReader, ErrorKind, Limits, SourceIdentity, SourceRevision,
    SourceSpan, SourceText,
};
use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    sync::Arc,
};

struct StreamInput {
    chars: Vec<char>,
    taken: Arc<std::sync::atomic::AtomicUsize>,
    cancellation: Cancellation,
    cancel_at: usize,
}
impl parrot_scheme_rust::DatumInput for StreamInput {
    fn peek(&mut self, ahead: usize) -> parrot_scheme_rust::Result<Option<char>> {
        Ok(self
            .chars
            .get(self.taken.load(std::sync::atomic::Ordering::SeqCst) + ahead)
            .copied())
    }
    fn take(&mut self) -> parrot_scheme_rust::Result<Option<char>> {
        let value = self.peek(0)?;
        if value.is_some() {
            let count = self.taken.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            if count == self.cancel_at {
                self.cancellation.cancel();
            }
        }
        Ok(value)
    }
}
#[test]
fn incremental_input_cancels_inside_tokens_and_after_the_last_character() {
    for source in ["abc", "abcdef"] {
        let token = Cancellation::default();
        let taken = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let input = StreamInput {
            chars: source.chars().collect(),
            taken: taken.clone(),
            cancellation: token.clone(),
            cancel_at: 3,
        };
        let mut reader = parrot_scheme_rust::StreamDatumReader::new(
            "stream.ss",
            input,
            Limits::default(),
            token,
        )
        .unwrap();
        let error = reader.read_next().unwrap_err();
        assert_eq!(error.kind, ErrorKind::Cancelled);
        assert_eq!(taken.load(std::sync::atomic::Ordering::SeqCst), 3);
        let span = error.span.unwrap();
        assert_eq!(span.start_byte, 3);
        assert_eq!(span.name, "stream.ss");
        assert!(span.source.is_none());
    }
}
#[test]
fn streamed_datums_match_text_reader_and_keep_synthetic_source_spans() {
    let source = "1\r\n#;(ignored) '(a . b) \"中😀\" #vu8(1 2) #|nested #|a|# end|# #`(a #,b)";
    let input = StreamInput {
        chars: source.chars().collect(),
        taken: Arc::default(),
        cancellation: Cancellation::default(),
        cancel_at: usize::MAX,
    };
    let mut stream = parrot_scheme_rust::StreamDatumReader::new(
        "stream",
        input,
        Limits::default(),
        Cancellation::default(),
    )
    .unwrap();
    let expected = reader("stream", source).read_all().unwrap();
    fn check(
        actual: &parrot_scheme_rust::LocatedDatum,
        expected: &parrot_scheme_rust::LocatedDatum,
    ) {
        assert_eq!(actual.value, expected.value);
        let mut span = expected.span.clone();
        span.source = None;
        assert_eq!(actual.span, span);
        assert_eq!(actual.children.len(), expected.children.len());
        for (a, b) in actual.children.iter().zip(&expected.children) {
            check(a, b);
        }
    }
    for node in expected {
        check(&stream.read_next().unwrap().unwrap(), &node);
    }
    assert!(stream.read_next().unwrap().is_none());
    assert!(stream.read_next().unwrap().is_none());
}
fn reader(name: &str, text: &str) -> DatumReader {
    DatumReader::new(name, text, Limits::default()).unwrap()
}

#[test]
fn identity_preserves_original_utf8() {
    let identity = SourceIdentity::text("program.ss", "; 中文😀\r\n42");
    assert_eq!(
        identity.sha256,
        "9900fe0b2a4f7e26954b2e3509980bfc9a5dcb64eea54154558f12adc8b8032c"
    );
    assert_eq!(identity.utf8_bytes, "; 中文😀\r\n42".len());
    assert_eq!(identity.name, "program.ss");
    assert_ne!(identity, SourceIdentity::text("program.ss", "; 中文😀\n42"));
    assert_eq!(
        SourceIdentity::text("42.ss", "42").sha256,
        "73475cb40a568e8da8a045ced110137e159f890ac4da883b6b17dc651b3a8049"
    );
    assert_ne!(identity, SourceIdentity::text("program.ss", "42"));
}
#[test]
fn identity_versions_names_and_hashes() {
    let a = SourceIdentity::text("same.ss", "42");
    let b = SourceIdentity::text("same.ss", "42");
    assert_eq!(a, b);
    let hash = |value: &SourceIdentity| {
        let mut h = DefaultHasher::new();
        value.hash(&mut h);
        h.finish()
    };
    assert_eq!(hash(&a), hash(&b));
    assert_ne!(a, SourceIdentity::text("same.ss", "43"));
    assert_ne!(a, SourceIdentity::text("other.ss", "42"));
    assert!(a.to_string().contains(&a.sha256));
}
#[test]
fn nested_spans_share_immutable_identity() {
    let source = "(a '\"😀\" #(1))";
    let root = reader("nested.ss", source).read_next().unwrap().unwrap();
    let identity = root.span.source.as_ref().unwrap();
    for node in [
        &root.children[0],
        &root.children[1].children[0],
        &root.children[1].children[1],
        &root.children[2].children[0],
    ] {
        assert!(SourceRevision::ptr_eq(
            identity,
            node.span.source.as_ref().unwrap()
        ));
    }
    assert_eq!(root.children[0].span.start_byte, 1);
    assert_eq!(root.children[0].span.end_byte, 2);
    assert_eq!(root.span.end_byte, source.len());
}
#[test]
fn utf8_byte_offsets_and_scalar_columns() {
    let forms = reader("unicode.scm", "\"中😀\" name\r\n42")
        .read_all()
        .unwrap();
    assert_eq!(forms[0].span.end_byte, 9);
    assert_eq!(forms[1].span.start_byte, 10);
    assert_eq!(forms[1].span.column, 6);
    assert_eq!(forms[2].span.line, 2);
    assert_eq!(forms[2].span.column, 1);
    assert_eq!(forms[2].value.write(), "42");
}
#[test]
fn incremental_positions_and_repeated_eof() {
    let mut r = reader("stream.ss", "1\r\n\"中\" #;ignored 2");
    assert_eq!(r.read_next().unwrap().unwrap().value.write(), "1");
    let text = r.read_next().unwrap().unwrap();
    assert_eq!(text.span.line, 2);
    assert_eq!(text.span.start_byte, 3);
    assert_eq!(r.read_next().unwrap().unwrap().value.write(), "2");
    assert!(r.read_next().unwrap().is_none());
    assert!(r.read_next().unwrap().is_none());
}
#[test]
fn incomplete_classification_is_explicit() {
    for source in ["(", "'", "#| comment", "\"abc", "(a .", "#;", "#\\"] {
        assert!(
            reader("read.ss", source).read_all().unwrap_err().incomplete,
            "{source}"
        );
    }
    for source in [")", "(a]", "\\z", "\"\\q\""] {
        assert!(
            !reader("read.ss", source).read_all().unwrap_err().incomplete,
            "{source}"
        );
    }
}
#[test]
fn reader_error_keeps_revision_after_later_reads() {
    let failure = reader("errors.ss", "(").read_all().unwrap_err();
    assert_eq!(
        failure.span.as_ref().unwrap().source.as_deref().unwrap(),
        &SourceIdentity::text("errors.ss", "(")
    );
    reader("errors.ss", "99").read_all().unwrap();
    assert_eq!(
        failure.span.as_ref().unwrap().source.as_deref().unwrap(),
        &SourceIdentity::text("errors.ss", "(")
    );
}
#[test]
fn compilation_and_runtime_errors_keep_named_revision() {
    let mut vm = parrot_scheme_rust::Vm::default();
    let compile = vm.eval_named("errors.ss", "(if)").unwrap_err();
    let runtime = vm.eval_named("errors.ss", "(car 1)").unwrap_err();
    assert_eq!(
        compile.span.as_ref().unwrap().source.as_deref().unwrap(),
        &SourceIdentity::text("errors.ss", "(if)")
    );
    assert_eq!(
        runtime.span.as_ref().unwrap().source.as_deref().unwrap(),
        &SourceIdentity::text("errors.ss", "(car 1)")
    );
    reader("errors.ss", "99").read_all().unwrap();
    assert_eq!(
        runtime.span.as_ref().unwrap().source.as_deref().unwrap(),
        &SourceIdentity::text("errors.ss", "(car 1)")
    );
    assert_eq!(runtime.span.as_ref().unwrap().to_string(), "errors.ss:1:1");
    assert_eq!(vm.eval_named("errors.ss", "42").unwrap().values, ["42"]);
}
#[test]
fn invalid_utf8_and_synthetic_spans_have_no_digest() {
    assert!(SourceSpan::synthetic("host", 0, 0, 1, 1).source.is_none());
    let failure = DatumReader::from_utf8("invalid", &[0xed, 0xa0, 0x80], Limits::default())
        .err()
        .unwrap();
    assert_eq!(failure.kind, ErrorKind::Reader);
    assert!(failure.span.unwrap().source.is_none());
}
#[cfg(feature = "std")]
#[test]
fn exported_macro_error_retains_its_defining_library_identity() {
    use parrot_scheme_rust::{Engine, EngineConfig};
    let library = "(library (bad) (export fail) (import (rnrs)) (define-syntax fail (identifier-syntax (car 1))))";
    let mut engine = Engine::new(EngineConfig {
        named_library_sources: vec![("bad.sls".into(), library.into())],
        ..Default::default()
    });
    let error = engine
        .evaluate_named("client.ss", "(import (rnrs) (bad)) fail")
        .unwrap_err();
    let span = error.span.unwrap();
    assert_eq!(span.name, "bad.sls");
    assert_eq!(
        span.source.as_deref().unwrap(),
        &SourceIdentity::text("bad.sls", library)
    );
}
#[test]
fn comments_do_not_appear_in_location_tree() {
    let forms = reader(
        "comments.scm",
        ";line\n#| outer #| inner |# |# '(1 #;ignored #t)",
    )
    .read_all()
    .unwrap();
    assert_eq!(forms.len(), 1);
    assert_eq!(forms[0].children.len(), 2);
    assert_eq!(forms[0].children[1].children.len(), 2);
    assert_eq!(forms[0].value.write(), "(quote (1 #t))");
}
#[test]
fn malformed_input_is_rejected() {
    for source in [
        "(",
        ")",
        "\"oops",
        "#|oops",
        "(1 . 2 3)",
        "\"\\q\"",
        "#unknown",
    ] {
        assert_eq!(
            reader("bad.scm", source).read_all().unwrap_err().kind,
            ErrorKind::Reader
        );
    }
}
#[test]
fn reader_uses_bounded_native_stack() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let source = format!("{}0{}", "(".repeat(120), ")".repeat(120));
            let root = reader("deep.ss", &source).read_next().unwrap().unwrap();
            assert_eq!(root.span.end_byte, source.len());
        })
        .unwrap()
        .join()
        .unwrap();
}
#[test]
fn cancelled_reader_rejects_empty_malformed_and_last_datum() {
    for source in ["", "(", "42"] {
        let token = Cancellation::default();
        token.cancel();
        assert_eq!(
            DatumReader::with_cancellation("reader.ss", source, Limits::default(), token)
                .err()
                .unwrap()
                .kind,
            ErrorKind::Cancelled
        );
    }
    let token = Cancellation::default();
    let mut r = DatumReader::with_cancellation("reader.ss", "42", Limits::default(), token.clone())
        .unwrap();
    token.cancel();
    assert_eq!(r.read_next().unwrap_err().kind, ErrorKind::Cancelled);
}
#[test]
fn line_endings_remain_distinct_bytes() {
    let source = SourceText::new("lines.ss", "中\r\n😀\r\u{85}x\u{2028}y\u{2029}z");
    for (needle, line, column) in [("😀", 2, 1), ("x", 3, 1), ("y", 4, 1), ("z", 4, 3)] {
        let offset = source.text().find(needle).unwrap();
        let span = source.span(offset, offset + needle.len());
        assert_eq!(span.line, line);
        assert_eq!(span.column, column);
    }
    assert_eq!(source.identity().utf8_bytes, source.text().len());
}

#[test]
fn source_revisions_retain_original_text_and_exact_utf8_slices() {
    let text = "; comment\r\n(中 \"😀\" a\\x20;b)";
    let root = reader("slices.ss", text).read_all().unwrap().remove(0);
    let source = root.span.source.as_ref().unwrap();
    assert_eq!(source.content(), text);
    assert_eq!(root.span.text().unwrap(), Some("(中 \"😀\" a\\x20;b)"));
    for (part, expected) in root.children.iter().zip(["中", "\"😀\"", "a\\x20;b"]) {
        assert_eq!(source.slice(&part.span).unwrap(), expected);
    }
    let end = SourceSpan {
        source: Some(source.clone()),
        ..SourceSpan::synthetic("slices.ss", source.utf8_bytes, source.utf8_bytes, 2, 1)
    };
    assert_eq!(source.slice(&end).unwrap(), "");
}

#[test]
fn source_slices_reject_revisions_bounds_and_partial_scalars() {
    let source = SourceRevision::try_new(SourceIdentity::text("same.ss", "中😀")).unwrap();
    let newer = SourceRevision::try_new(SourceIdentity::text("same.ss", "中😃")).unwrap();
    let position = |owner: Option<SourceRevision>, start, end| SourceSpan {
        source: owner,
        ..SourceSpan::synthetic("same.ss", start, end, 1, 1)
    };
    assert!(source.slice(&position(Some(newer), 0, 3)).is_err());
    assert!(source.slice(&position(None, 0, 3)).is_err());
    for (start, end) in [(usize::MAX, 0), (0, 8), (3, 2), (1, 3), (0, 1), (3, 6)] {
        assert!(
            source
                .slice(&position(Some(source.clone()), start, end))
                .is_err()
        );
    }
    assert_eq!(
        source.slice(&position(Some(source.clone()), 0, 3)).unwrap(),
        "中"
    );
    assert_eq!(
        source.slice(&position(Some(source.clone()), 3, 7)).unwrap(),
        "😀"
    );
    assert_eq!(
        SourceSpan::synthetic("stream", 0, 0, 1, 1).text().unwrap(),
        None
    );
}

#[test]
fn source_lines_support_every_physical_ending_and_preserve_paragraph_separators() {
    for ending in ["\n", "\r", "\r\n", "\u{85}", "\r\u{85}", "\u{2028}"] {
        let source = SourceIdentity::text(
            "lines.ss",
            &format!("中{ending}{ending}😀\u{2029}x{ending}"),
        );
        for (number, expected) in [
            (1, Some("中")),
            (2, Some("")),
            (3, Some("😀\u{2029}x")),
            (4, Some("")),
            (5, None),
        ] {
            assert_eq!(source.line(number).unwrap(), expected);
        }
        assert!(source.line(0).is_err());
    }
    let empty = SourceIdentity::text("empty.ss", "");
    assert_eq!(empty.line(1).unwrap(), Some(""));
    assert_eq!(empty.line(2).unwrap(), None);
}

#[test]
fn old_closures_keep_their_original_text_after_redefinition() {
    let original = "(define (f) (car 1)) (define old f)";
    let mut vm = parrot_scheme_rust::Vm::default();
    vm.enable_interaction().unwrap();
    vm.eval_named("same.ss", original).unwrap();
    vm.eval_named("same.ss", "(define (f) 42)").unwrap();
    let error = vm.eval_named("same.ss", "(old)").unwrap_err();
    let span = error.span.as_ref().unwrap();
    assert_eq!(span.source.as_ref().unwrap().content(), original);
    assert_eq!(span.text().unwrap(), Some("(car 1)"));
    assert_eq!(vm.eval_named("same.ss", "(f)").unwrap().values, ["42"]);
    assert_eq!(span.source.as_ref().unwrap().content(), original);
}

#[test]
fn public_identity_rejects_unpaired_utf16_before_creating_a_digest() {
    for text in [
        vec![0xd800],
        vec![0xdc00],
        vec![0x61, 0xd800, 0x62],
        vec![0xd800, 0xd800],
    ] {
        assert!(SourceIdentity::from_utf16("invalid.ss", &text).is_err());
    }
    assert_eq!(
        SourceIdentity::from_utf16("valid.ss", &[0xd83d, 0xde00])
            .unwrap()
            .content(),
        "😀"
    );
}
#[test]
fn reader_limits_before_stack_overflow_and_linear_token_work() {
    let started = std::time::Instant::now();
    for (source, kind) in [
        (
            format!("{}0{}", "(".repeat(140), ")".repeat(140)),
            ErrorKind::Restriction,
        ),
        ("中".repeat(400_000), ErrorKind::Restriction),
        (format!("{}1", "#e".repeat(40_000)), ErrorKind::Reader),
    ] {
        let error = DatumReader::new("limit.ss", &source, Limits::default())
            .and_then(|mut r| r.read_all())
            .unwrap_err();
        assert_eq!(error.kind, kind);
    }
    assert!(started.elapsed() < std::time::Duration::from_secs(2));
    assert!(matches!(
        reader("scalar.ss", "#t")
            .read_next()
            .unwrap()
            .unwrap()
            .value,
        Datum::Boolean(true)
    ));
}

#[test]
fn invalid_source_points_to_first_rejected_scalar() {
    let prefix = ";😀\r\n;中\r\u{85};😀";
    let mut cases = Vec::new();
    for suffix in [&[0xd800][..], &[0xdc00], &[0xd800, b'x' as u16]] {
        let units = prefix
            .encode_utf16()
            .chain(suffix.iter().copied())
            .collect::<Vec<_>>();
        let error = DatumReader::from_utf16("bad.ss", &units, Limits::default())
            .err()
            .unwrap();
        cases.push((error, ErrorKind::Reader, 19, 3, 3));
    }
    let bytes = [prefix.as_bytes(), &[0xff]].concat();
    cases.push((
        DatumReader::from_utf8("bad.ss", &bytes, Limits::default())
            .err()
            .unwrap(),
        ErrorKind::Reader,
        19,
        3,
        3,
    ));
    let oversized = " ".repeat(1_048_570) + "\r\n中😀";
    for error in [
        DatumReader::new("large.ss", &oversized, Limits::default())
            .err()
            .unwrap(),
        DatumReader::from_utf8("large.ss", oversized.as_bytes(), Limits::default())
            .err()
            .unwrap(),
        DatumReader::from_utf16(
            "large.ss",
            &oversized.encode_utf16().collect::<Vec<_>>(),
            Limits::default(),
        )
        .err()
        .unwrap(),
    ] {
        cases.push((error, ErrorKind::Restriction, 1_048_575, 2, 2));
    }
    let mut vm = parrot_scheme_rust::Vm::default();
    let error = vm.eval_named("large.ss", &oversized).unwrap_err();
    cases.push((error, ErrorKind::Restriction, 1_048_575, 2, 2));
    assert_eq!(vm.eval("42").unwrap().values, ["42"]);

    // The rejected supplementary scalar follows a compacted stream prefix.
    let position = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let input = StreamInput {
        chars: "1\r\n中 😀".chars().collect(),
        taken: position.clone(),
        cancellation: Cancellation::default(),
        cancel_at: usize::MAX,
    };
    let mut stream = parrot_scheme_rust::StreamDatumReader::new(
        "stream.ss",
        input,
        Limits {
            source_bytes: 8,
            ..Limits::default()
        },
        Cancellation::default(),
    )
    .unwrap();
    assert!(stream.read_next().unwrap().is_some());
    assert!(stream.read_next().unwrap().is_some());
    let rejected = stream.read_next().unwrap_err();
    cases.push((rejected, ErrorKind::Restriction, 7, 2, 3));
    for (error, kind, byte, line, column) in cases {
        assert_eq!(error.kind, kind);
        assert_eq!(error.offset, Some(byte));
        let span = error.span.unwrap();
        assert_eq!(
            (span.start_byte, span.end_byte, span.line, span.column),
            (byte, byte, line, column)
        );
        assert!(span.source.is_none());
    }
}

#[test]
fn source_ending_exactly_at_the_byte_limit_keeps_its_revision_and_coordinates() {
    let text = " ".repeat(1_048_569) + "\r\n中 7";
    let units = text.encode_utf16().collect::<Vec<_>>();
    for mut reader in [
        DatumReader::new("boundary.ss", &text, Limits::default()).unwrap(),
        DatumReader::from_utf8("boundary.ss", text.as_bytes(), Limits::default()).unwrap(),
        DatumReader::from_utf16("boundary.ss", &units, Limits::default()).unwrap(),
    ] {
        let forms = reader.read_all().unwrap();
        assert_eq!(forms.len(), 2);
        let span = &forms[1].span;
        assert_eq!(
            (span.start_byte, span.end_byte, span.line, span.column),
            (1_048_575, 1_048_576, 2, 3)
        );
        assert_eq!(span.text().unwrap(), Some("7"));
        assert_eq!(
            span.source.as_ref().unwrap().sha256,
            reader.source().identity().sha256
        );
    }
}
