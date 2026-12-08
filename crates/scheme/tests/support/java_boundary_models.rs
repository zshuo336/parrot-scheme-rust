use parrot_scheme_rust::{Datum, ErrorKind, Limits, ResourceLimits, Vm};

fn run(vm: &mut Vm, source: &str) -> parrot_scheme_rust::Evaluation {
    vm.eval_named(
        "boundary.ss",
        &format!("(import (rnrs) (rnrs mutable-strings)) {source}"),
    )
    .unwrap()
}
fn yes(vm: &mut Vm, source: &str) {
    assert_eq!(run(vm, source).values, ["#t"], "{source}");
}

#[test]
fn every_port_arity_and_custom_callback_slot_is_checked_before_io() {
    let mut vm = Vm::default();
    let rows = "eof-object:0:0 eof-object?:1:1 port?:1:1 input-port?:1:1 output-port?:1:1 textual-port?:1:1 binary-port?:1:1 port-transcoder:1:1 transcoded-port:2:2 port-has-port-position?:1:1 port-position:1:1 port-has-set-port-position!?:1:1 set-port-position!:2:2 close-port:1:1 call-with-port:2:2 buffer-mode?:1:1 output-port-buffer-mode:1:1 port-eof?:1:1 open-file-input-port:1:4 open-bytevector-input-port:1:2 open-string-input-port:1:1 standard-input-port:0:0 current-input-port:0:0 make-custom-binary-input-port:5:5 make-custom-textual-input-port:5:5 get-u8:1:1 lookahead-u8:1:1 get-bytevector-n:2:2 get-bytevector-n!:4:4 get-bytevector-some:1:1 get-bytevector-all:1:1 get-char:1:1 lookahead-char:1:1 get-string-n:2:2 get-string-n!:4:4 get-string-all:1:1 get-line:1:1 get-datum:1:1 flush-output-port:1:1 open-file-output-port:1:4 open-bytevector-output-port:0:1 call-with-bytevector-output-port:1:2 open-string-output-port:0:0 call-with-string-output-port:1:1 standard-output-port:0:0 standard-error-port:0:0 current-output-port:0:0 current-error-port:0:0 make-custom-binary-output-port:5:5 make-custom-textual-output-port:5:5 put-u8:2:2 put-bytevector:2:4 put-char:2:2 put-string:2:4 put-datum:2:2 open-file-input/output-port:1:4 make-custom-binary-input/output-port:6:6 make-custom-textual-input/output-port:6:6 open-input-file:1:1 open-output-file:1:1 close-input-port:1:1 close-output-port:1:1 read-char:0:1 peek-char:0:1 read:0:1 write-char:1:2 newline:0:1 display:1:2 write:1:2 call-with-input-file:2:2 call-with-output-file:2:2 with-input-from-file:2:2 with-output-to-file:2:2 file-exists?:1:1 delete-file:1:1";
    for row in rows.split_whitespace() {
        let parts = row.split(':').collect::<Vec<_>>();
        let min = parts[1].parse::<i32>().unwrap();
        let max = parts[2].parse::<i32>().unwrap();
        for count in [min - 1, max + 1].into_iter().filter(|n| *n >= 0) {
            let args = vec!["#f"; count as usize].join(" ");
            yes(
                &mut vm,
                &format!(
                    "(guard (c ((assertion-violation? c) #t) (else #f)) ({} {args}) #f)",
                    parts[0]
                ),
            );
        }
    }
    for kind in ["binary", "textual"] {
        for direction in ["input", "output", "input/output"] {
            let count = if direction == "input/output" { 6 } else { 5 };
            for invalid in 0..count {
                let mut args = vec!["#f"; count];
                args[0] = "\"contract\"";
                args[1] = "(lambda args (raise 'unexpected))";
                if count == 6 {
                    args[2] = "(lambda args (raise 'unexpected))";
                }
                args[invalid] = "17";
                yes(
                    &mut vm,
                    &format!(
                        "(guard (c ((assertion-violation? c) #t) (else #f)) (make-custom-{kind}-{direction}-port {}) #f)",
                        args.join(" ")
                    ),
                );
            }
        }
    }
}

#[test]
fn output_slices_and_partial_input_counts_match_independent_ranges() {
    let mut vm = Vm::default();
    let scalars = ['A', '\u{1f600}', '\0', '\u{301}', '\u{10ffff}'];
    let text = Datum::String(scalars.iter().collect()).write();
    for start in 0..=scalars.len() {
        for count in 0..=scalars.len() - start {
            let expected = Datum::String(scalars[start..start + count].iter().collect()).write();
            assert_eq!(run(&mut vm, &format!("(let-values (((p extract) (open-string-output-port))) (put-string p {text} {start} {count}) (extract))")).values, [expected]);
            let bytes =
                Datum::Bytevector((start..start + count).map(|i| (i * 50) as u8).collect()).write();
            assert_eq!(run(&mut vm, &format!("(let-values (((p extract) (open-bytevector-output-port))) (put-bytevector p #vu8(0 50 100 150 200) {start} {count}) (extract))")).values, [bytes]);
        }
    }
    for available in 0usize..=5 {
        for requested in 0usize..=7 {
            let read = available.min(requested);
            let count = if available == 0 && requested > 0 {
                "eof".to_string()
            } else {
                read.to_string()
            };
            let buffer =
                Datum::String(format!(".{}{}", "a".repeat(read), ".".repeat(8 - read))).write();
            let eof = if read == available { "#t" } else { "#f" };
            assert_eq!(run(&mut vm, &format!("(define p (open-string-input-port (make-string {available} #\\a))) (define b (make-string 9 #\\.)) (define n (get-string-n! p b 1 {requested})) (list (if (eof-object? n) 'eof n) b (port-eof? p))")).values, [format!("({count} {buffer} {eof})")]);
        }
    }
}

#[test]
fn deep_control_limits_and_call_trace_truncation_preserve_recovery() {
    let result = run(
        &mut Vm::default(),
        "(let loop ((n 12000)) (if (zero? n) 0 (+ 1 (loop (- n 1)))))",
    );
    assert_eq!(result.values, ["12000"]);
    assert!(result.statistics.max_frames >= 12000);
    let result = run(
        &mut Vm::default(),
        "(let loop ((n 100000) (sum 0)) (if (zero? n) sum (loop (- n 1) (+ sum n))))",
    );
    assert_eq!(result.values, ["5000050000"]);
    assert!(result.statistics.max_frames <= 4);
    for (snapshot, source, domain) in [
        (
            1 << 20,
            "(guard (c (else 'swallowed)) (let loop () (+ 1 (loop))))",
            "Allocation",
        ),
        (
            65536,
            "(let loop ((n 5000)) (if (zero? n) (call/cc (lambda (k) 42)) (+ 1 (loop (- n 1)))))",
            "snapshot",
        ),
    ] {
        let mut vm = Vm::new(Limits {
            resources: ResourceLimits {
                allocation_bytes: 16 << 20,
                source_bytes: 1 << 20,
                snapshot_bytes: snapshot,
                ..Default::default()
            },
            ..Default::default()
        })
        .unwrap();
        let error = vm
            .eval_named("depth.ss", &format!("(import (rnrs)) {source}"))
            .unwrap_err();
        assert_eq!(error.kind, ErrorKind::Resource);
        assert!(error.message.contains(domain), "{error:?}");
        if domain == "Allocation" {
            assert!(error.call_trace().truncated());
        }
        assert_eq!(run(&mut vm, "42").values, ["42"]);
    }
}

#[test]
fn prefix_search_budget_and_body_scope_keep_tail_frames_and_values() {
    let result = run(
        &mut Vm::default(),
        "(let loop ((n 10000)) (if (= n 0) 42 (for-all (lambda (x y) (exists (lambda (z) (loop (- n 1))) (list (+ x y)))) '(1) '(2))))",
    );
    assert_eq!(result.values, ["42"]);
    assert!(result.statistics.max_frames < 20);
    let mut vm = Vm::new(Limits {
        instructions: 10000,
        ..Default::default()
    })
    .unwrap();
    let error = vm.eval("(import (rnrs) (rnrs mutable-pairs)) (define xs (list 1)) (set-cdr! xs xs) (find even? xs)").unwrap_err();
    assert_eq!(error.kind, ErrorKind::Resource);
    assert_eq!(run(&mut vm, "(+ 40 2)").values, ["42"]);
    let result = run(
        &mut Vm::default(),
        "(let loop ((n 10000) (remaining 10000)) (define n (- remaining 1)) (if (= n 0) (values 42 43) (loop n n)))",
    );
    assert_eq!(result.values, ["42", "43"]);
    assert!(result.statistics.max_frames <= 2);
}

#[test]
fn top_level_source_order_and_final_value_bundles_are_preserved() {
    let mut vm = Vm::default();
    let result = run(
        &mut vm,
        "(display 'a) (define x (begin (display 'b) 41)) (display x) (define y (begin (display 'c) (+ x 1))) (list x y)",
    );
    assert_eq!(result.values, ["(41 42)"]);
    assert_eq!(result.output, "ab41c");
    assert_eq!(
        run(
            &mut vm,
            "(values 1 2) (define answer 42) (values) (values answer 43)"
        )
        .values,
        ["42", "43"]
    );
}

#[test]
fn huge_indices_and_immutable_symbol_storage_keep_assertion_domains() {
    let mut vm = Vm::default();
    for index in ["1", "1048576", "1099511627776", "(expt 2 4096)"] {
        for form in [
            format!("(vector-ref '#(42) {index})"),
            format!("(string-ref \"x\" {index})"),
            format!("(bytevector-u8-ref #vu8(42) {index})"),
            format!("(list-ref '(42) {index})"),
            format!("(vector-set! (vector 42) {index} 0)"),
            format!("(string-set! (string #\\x) {index} #\\y)"),
            format!("(bytevector-u8-set! (make-bytevector 1) {index} 0)"),
        ] {
            yes(
                &mut vm,
                &format!("(guard (c ((assertion-violation? c) #t) (else #f)) {form} #f)"),
            );
        }
    }
    for name in ["constant", "", "a\\x1F600;"] {
        let result = run(
            &mut vm,
            &format!("(symbol->string (string->symbol \"{name}\"))"),
        );
        assert_eq!(
            vm.value_kind(&result.objects[0]).unwrap(),
            parrot_scheme_rust::ValueKind::String
        );
        assert!(!vm.value_is_mutable(&result.objects[0]).unwrap());
    }
    for prefix in ["char", "string"] {
        for op in ["=?", "<?", ">?", "<=?", ">=?"] {
            let valid = if prefix == "char" { "#\\a" } else { "\"a\"" };
            for args in [
                String::new(),
                valid.into(),
                format!("#f {valid}"),
                format!("{valid} #f"),
                format!("{valid} {valid} #f"),
            ] {
                yes(
                    &mut vm,
                    &format!(
                        "(guard (c ((assertion-violation? c) #t) (else #f)) ({prefix}-ci{op} {args}) #f)"
                    ),
                );
            }
        }
    }
}

#[test]
fn exit_status_translation_is_local_to_each_evaluation() {
    let mut vm = Vm::default();
    for (argument, status) in [
        ("", 0),
        ("#t", 0),
        ("#f", 1),
        ("17", 17),
        ("2147483648", i32::MIN),
        ("-2147483649", i32::MAX),
        ("(+ (expt 2 80) 7)", 7),
        ("(- (+ (expt 2 80) 7))", -7),
        ("'normal", 0),
        ("\"normal\"", 0),
    ] {
        let result = run(
            &mut vm,
            &format!(
                "(guard (c (else (display 'caught))) (exit {argument})) (display 'unreachable)"
            ),
        );
        assert_eq!(result.exit_status, Some(status));
        assert!(result.output.is_empty());
        assert_eq!(run(&mut vm, "42").values, ["42"]);
    }
}

#[cfg(feature = "std")]
#[test]
fn actual_file_deletion_keeps_filename_condition_and_removes_the_file() {
    let directory = std::env::temp_dir().join(format!(
        "scheme-file-contract-{}-{:?}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&directory).unwrap();
    let path = directory.join("name with spaces.txt");
    std::fs::write(&path, b"payload").unwrap();
    let name = Datum::String(path.to_str().unwrap().into()).write();
    let mut vm = Vm::default();
    vm.set_filesystem(Some(std::sync::Arc::new(parrot_scheme_rust::OsFileSystem)))
        .unwrap();
    assert_eq!(run(&mut vm, &format!("(list (file-exists? {name}) (begin (delete-file {name}) (file-exists? {name})) (guard (c ((i/o-file-does-not-exist-error? c) (string=? (i/o-error-filename c) {name})) (else #f)) (delete-file {name}) #f))")).values, ["(#t #f #t)"]);
    assert!(!path.exists());
    std::fs::remove_dir(directory).unwrap();
}

#[test]
fn condition_hierarchy_matches_every_independent_parent_chain() {
    let types = [
        (
            "message",
            "condition",
            "make-message-condition 'message",
            "message-condition?",
        ),
        ("warning", "condition", "make-warning", "warning?"),
        (
            "serious",
            "condition",
            "make-serious-condition",
            "serious-condition?",
        ),
        ("error", "serious", "make-error", "error?"),
        ("violation", "serious", "make-violation", "violation?"),
        (
            "assertion",
            "violation",
            "make-assertion-violation",
            "assertion-violation?",
        ),
        (
            "irritants",
            "condition",
            "make-irritants-condition '(1 2)",
            "irritants-condition?",
        ),
        (
            "who",
            "condition",
            "make-who-condition 'source",
            "who-condition?",
        ),
        (
            "non-continuable",
            "violation",
            "make-non-continuable-violation",
            "non-continuable-violation?",
        ),
        (
            "implementation-restriction",
            "violation",
            "make-implementation-restriction-violation",
            "implementation-restriction-violation?",
        ),
        (
            "lexical",
            "violation",
            "make-lexical-violation",
            "lexical-violation?",
        ),
        (
            "no-infinities",
            "implementation-restriction",
            "make-no-infinities-violation",
            "no-infinities-violation?",
        ),
        (
            "no-nans",
            "implementation-restriction",
            "make-no-nans-violation",
            "no-nans-violation?",
        ),
        (
            "syntax",
            "violation",
            "make-syntax-violation 'form 'subform",
            "syntax-violation?",
        ),
        (
            "undefined",
            "violation",
            "make-undefined-violation",
            "undefined-violation?",
        ),
        ("i/o", "error", "make-i/o-error", "i/o-error?"),
        ("i/o-read", "i/o", "make-i/o-read-error", "i/o-read-error?"),
        (
            "i/o-write",
            "i/o",
            "make-i/o-write-error",
            "i/o-write-error?",
        ),
        (
            "i/o-invalid-position",
            "i/o",
            "make-i/o-invalid-position-error 12",
            "i/o-invalid-position-error?",
        ),
        (
            "i/o-filename",
            "i/o",
            "make-i/o-filename-error \"file\"",
            "i/o-filename-error?",
        ),
        (
            "i/o-file-protection",
            "i/o-filename",
            "make-i/o-file-protection-error \"file\"",
            "i/o-file-protection-error?",
        ),
        (
            "i/o-file-is-read-only",
            "i/o-file-protection",
            "make-i/o-file-is-read-only-error \"file\"",
            "i/o-file-is-read-only-error?",
        ),
        (
            "i/o-file-already-exists",
            "i/o-filename",
            "make-i/o-file-already-exists-error \"file\"",
            "i/o-file-already-exists-error?",
        ),
        (
            "i/o-file-does-not-exist",
            "i/o-filename",
            "make-i/o-file-does-not-exist-error \"file\"",
            "i/o-file-does-not-exist-error?",
        ),
        (
            "i/o-port",
            "i/o",
            "make-i/o-port-error (current-output-port)",
            "i/o-port-error?",
        ),
        (
            "i/o-decoding",
            "i/o-port",
            "make-i/o-decoding-error (current-input-port)",
            "i/o-decoding-error?",
        ),
        (
            "i/o-encoding",
            "i/o-port",
            "make-i/o-encoding-error (current-output-port) #\\x",
            "i/o-encoding-error?",
        ),
    ];
    let mut source = format!(
        "(define vals (list {})) (define predicates (list {})) (list ",
        types
            .iter()
            .map(|t| format!("({})", t.2))
            .collect::<Vec<_>>()
            .join(" "),
        types.iter().map(|t| t.3).collect::<Vec<_>>().join(" ")
    );
    let mut rows = Vec::new();
    for (i, ty) in types.iter().enumerate() {
        source.push_str(&format!(
            "(map (lambda (p) (p (list-ref vals {i}))) predicates) "
        ));
        let mut row = Vec::new();
        for predicate in &types {
            let mut ancestor = Some(ty.0);
            let mut matched = false;
            while let Some(name) = ancestor {
                matched |= name == predicate.0;
                ancestor = types.iter().find(|t| t.0 == name).map(|t| t.1);
            }
            row.push(if matched { "#t" } else { "#f" });
        }
        rows.push(format!("({})", row.join(" ")));
    }
    source.push(')');
    assert_eq!(
        run(&mut Vm::default(), &source).values,
        [format!("({})", rows.join(" "))]
    );
}

#[test]
fn version_matching_preserves_every_boolean_grammar_shape() {
    let rows = [
        ("()", true),
        ("(1)", true),
        ("(1 2)", true),
        ("(1 2 3)", true),
        ("(1 2 3 4)", false),
        ("(2)", false),
        ("((>= 1) (<= 2) (not 4))", true),
        ("((and (>= 0) (<= 1)) (or 0 2) (not (or 0 1 2)))", true),
        ("(and (1) ((>= 1) (<= 2)))", true),
        ("(or (2) (1 2))", true),
        ("(not (2))", true),
        ("(and)", true),
        ("(or)", false),
        ("(not ())", false),
        ("((or))", false),
        ("((and))", true),
        ("((not (and)))", false),
        ("((not (or)))", true),
        ("(not (not (1)))", true),
        ("(and (1) (or))", false),
        ("((and 1 (not 2)) 2 (<= 3))", true),
        ("((not 1))", false),
    ];
    for (version, matches) in rows {
        let source = format!(
            "(library (contract versions (1 2 3)) (export value) (import (rnrs)) (define value 42)) (import (contract versions {version})) value"
        );
        let result = Vm::default().eval(&source);
        if matches {
            assert_eq!(result.unwrap().values, ["42"], "{version}");
        } else {
            let error = result.unwrap_err();
            assert_eq!(error.kind, ErrorKind::Library);
            assert!(error.message.contains("No matching library"), "{error:?}");
        }
    }
    let error = Vm::default()
        .eval("(library (same) (export) (import)) (library (same ()) (export) (import)) (import) 1")
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Library);
    assert!(
        error.message.contains("Duplicate library identity"),
        "{error:?}"
    );
}
