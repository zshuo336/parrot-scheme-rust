use parrot_scheme_rust::{Engine, EngineConfig, ErrorKind, Limits, ResourceLimits, Vm};

fn restricted(forms: &[&str]) {
    let mut vm = Vm::default();
    for form in forms {
        let source = format!(
            "(import (rnrs) (rnrs eval)) (guard (c ((implementation-restriction-violation? c) 'restriction) (else 'wrong)) {form} 'unexpected)"
        );
        assert_eq!(
            vm.eval(&source).expect(form).values,
            ["restriction"],
            "{form}"
        );
        assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
    }
}
#[test]
fn list_materialization_capacity_uses_the_dynamic_handler() {
    restricted(&[
        "(let ((xs (cons 0 (cons 0 (vector->list (make-vector 1048575 0)))))) (list->vector xs))",
    ]);
}

#[test]
fn exact_magnitude_exponent_conversion_limits_are_catchable() {
    restricted(&[
        "(expt 2 18446744073709551616)",
        "(expt 2 -18446744073709551616)",
        "(expt 1+i 18446744073709551616)",
        "(bitwise-copy-bit 0 (expt 2 100) 1)",
    ]);
}
#[test]
fn decimal_exponent_outside_range_is_a_reader_restriction() {
    restricted(&[
        r##"(read (open-string-input-port "#e1e-2147483648"))"##,
        r##"(get-datum (open-string-input-port "#e1e2147483649"))"##,
    ]);
}

#[test]
fn port_restriction_reports_the_input_position_and_consumes_the_token() {
    let mut vm = Vm::default();
    for (port, detail) in [
        ("src", "Decimal exponent exceeds representable range"),
        (
            r#"(make-custom-textual-input-port "stream"
                (lambda (b i n) (let ((k (get-string-n! src b i n)))
                                  (if (eof-object? k) 0 k))) #f #f #f)"#,
            "<input-token>:1:15 [restriction] Decimal exponent exceeds representable range",
        ),
    ] {
        let program = format!(
            r#"(import (rnrs))
               (let* ((src (open-string-input-port "3\n#e1e2147483649 42")) (p {port}))
                 (let* ((first (read p))
                        (failure (guard (c ((implementation-restriction-violation? c)
                                            (condition-message c))) (get-datum p))))
                   (list first failure (read p))))"#
        );
        assert_eq!(
            vm.eval(&program).unwrap().values,
            [format!(
                "(3 \"<input-port>:2:15 [restriction] {detail}\" 42)"
            )]
        );
    }
}

#[test]
fn string_and_unicode_expansion_limits_are_catchable() {
    restricted(&[
        "(string-upcase (make-string 400000 #\\xFB03))",
        "(string-upcase (make-string 1048575 #\\xFB03))",
        "(string-append (make-string 600000 #\\a) (make-string 600000 #\\b))",
    ]);
}
#[test]
fn ordinary_and_callback_readers_raise_restrictions_for_legal_deep_data() {
    let data = "(string-append (make-string 150 #\\() \"0\" (make-string 150 #\\)))";
    restricted(&[
        &format!("(get-datum (open-string-input-port {data}))"),
        &format!(
            "(let* ((raw (open-string-input-port {data})) (p (make-custom-textual-input-port \"chunks\" (lambda (b start n) (let ((k (get-string-n! raw b start (min n 1)))) (if (eof-object? k) 0 k))) #f #f #f))) (get-datum p))"
        ),
    ]);
}
#[test]
fn eval_datum_and_compiler_limits_use_calling_handler() {
    restricted(&[
        "(eval (let loop ((n 150) (d 42)) (if (zero? n) d (loop (- n 1) (list 'begin d)))) (environment '(rnrs)))",
        "(eval '(let () (define-syntax again (syntax-rules () ((_) (again)))) (again)) (environment '(rnrs)))",
    ]);
}
#[test]
fn compound_condition_and_record_depth_limits_are_catchable() {
    restricted(&[
        "(apply condition (vector->list (make-vector 65537 (make-warning))))",
        "(let loop ((n 130) (parent #f)) (if (zero? n) parent (loop (- n 1) (make-record-type-descriptor 'node parent #f #f #f '#()))))",
    ]);
}
#[test]
fn rejected_file_capacity_allows_close_and_descriptor_reuse() {
    let path = std::env::temp_dir().join(format!(
        "scheme-intrinsic-capacity-{}.bin",
        std::process::id()
    ));
    let filename = parrot_scheme_rust::Datum::String(path.to_string_lossy().into()).write();
    let source = format!(
        "(import (rnrs)) (define ports '()) (define result (guard (c ((implementation-restriction-violation? c) 'restriction) (else 'wrong)) (do ((n 0 (+ n 1))) ((= n 257)) (set! ports (cons (open-file-output-port {filename} (file-options no-fail)) ports))) 'unexpected)) (for-each close-port ports) (define next (open-file-output-port {filename} (file-options no-fail))) (put-u8 next 42) (close-port next) (list result (file-exists? {filename}))"
    );
    let result = Vm::default().eval(&source);
    let _ = std::fs::remove_file(path);
    assert_eq!(result.unwrap().values, ["(restriction #t)"]);
}
#[test]
fn uncaught_restriction_does_not_poison_interaction() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    session.evaluate("init.ss", "(define n 40)").unwrap();
    let error = session
        .evaluate("limit.ss", "(expt 2 18446744073709551616)")
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Restriction);
    assert_eq!(
        session.evaluate("reuse.ss", "(+ n 2)").unwrap().values,
        ["42"]
    );
}
#[test]
fn explicit_allocation_work_and_instruction_limits_remain_host_failures() {
    for resources in [
        ResourceLimits {
            allocation_bytes: 2 << 20,
            source_bytes: 1 << 20,
            snapshot_bytes: 1 << 20,
            ..Default::default()
        },
        ResourceLimits {
            allocation_bytes: 64 << 20,
            source_bytes: 1 << 20,
            snapshot_bytes: 1 << 20,
            work_units: 100_000,
        },
    ] {
        let mut vm = Vm::new(Limits {
            resources,
            ..Default::default()
        })
        .unwrap();
        let error = vm.eval("(import (rnrs)) (guard (c (else 'swallowed)) (let loop () (make-bytevector 65536) (loop)))").unwrap_err();
        assert_eq!(error.kind, ErrorKind::Resource);
        assert_eq!(vm.eval("(import (rnrs)) 42").unwrap().values, ["42"]);
    }
    let mut engine = Engine::new(EngineConfig {
        limits: Limits {
            instructions: 10_000,
            ..Default::default()
        },
        ..Default::default()
    });
    assert_eq!(
        engine
            .evaluate("(import (rnrs)) (guard (c (else 'swallowed)) (let loop () (loop)))")
            .unwrap_err()
            .kind,
        ErrorKind::Resource
    );
}
#[test]
fn cancellation_remains_host_failure_with_a_language_handler() {
    let mut engine = Engine::default();
    let fiber = engine
        .start("(import (rnrs)) (guard (c (else 'swallowed)) 42)")
        .unwrap();
    fiber.cancel();
    assert_eq!(
        fiber.run_slice(10_000).unwrap_err().kind,
        ErrorKind::Cancelled
    );
    assert_eq!(
        engine.evaluate("(import (rnrs)) 42").unwrap().values,
        ["42"]
    );
}
