use parrot_scheme_rust::{
    Cancellation, CompilationInspector, Engine, EngineConfig, ErrorKind, INSTRUCTION_SET_VERSION,
    Limits, ResourceLimits, instruction_set,
};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn unaffordable_hashtable_clear_preserves_entries_in_the_interaction() {
    let mut engine = Engine::new(EngineConfig {
        limits: Limits {
            resources: ResourceLimits {
                allocation_bytes: 512 * 1024,
                source_bytes: 65536,
                snapshot_bytes: 65536,
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    });
    let repl = engine.interaction().unwrap();
    repl.evaluate(
        "setup.ss",
        "(define h (make-eq-hashtable)) (hashtable-set! h 'key 42)",
    )
    .unwrap();
    let error = repl
        .evaluate("clear.ss", "(hashtable-clear! h 1048576)")
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Resource);
    assert_eq!(
        repl.evaluate(
            "read.ss",
            "(list (hashtable-size h) (hashtable-ref h 'key #f))"
        )
        .unwrap()
        .values,
        ["(1 42)"]
    );
}

fn check(engine: &mut Engine, name: &str, body: &str, expected: &str) {
    assert_eq!(
        engine
            .evaluate_named(name, &format!("(import (rnrs) (rnrs eval)) {body}"))
            .unwrap()
            .values,
        [expected],
        "{body}"
    );
}

#[test]
fn vm_contract_probe_keeps_all_public_checks() {
    assert_eq!(INSTRUCTION_SET_VERSION, 1);
    assert_eq!(instruction_set().len(), 24);
    assert_eq!(
        instruction_set()
            .iter()
            .map(|entry| entry.opcode)
            .collect::<BTreeSet<_>>()
            .len(),
        24
    );
    let libraries = BTreeMap::from([(
        "x.sls".into(),
        "(library (x) (export p) (import (rnrs)) (define (p) 1) (display \"init\"))".into(),
    )]);
    let limits = Limits {
        instructions: 100000,
        ..Default::default()
    };
    let listing = CompilationInspector::disassemble(
        "code.ss",
        "(import (rnrs) (x)) (define (f x) (lambda (y) (+ x y))) (display \"must-not-run\") (f 1)",
        &libraries,
        limits.clone(),
        Cancellation::default(),
    )
    .unwrap();
    assert!(!listing.truncated);
    assert!(listing.transformer_output.is_empty());
    for expected in ["x.sls", "depth=1", "CLOSURE code #", &listing.source_sha256] {
        assert!(
            listing
                .bytecode()
                .iter()
                .any(|line| line.contains(expected)),
            "{expected}"
        );
    }
    let token = Cancellation::default();
    token.cancel();
    assert_eq!(
        CompilationInspector::disassemble("x", "42", &BTreeMap::new(), limits, token)
            .unwrap_err()
            .kind,
        ErrorKind::Cancelled
    );
    let limits = Limits {
        instructions: 10000,
        resources: ResourceLimits {
            allocation_bytes: 1024,
            source_bytes: 1024,
            snapshot_bytes: 0,
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(
        CompilationInspector::disassemble(
            "x",
            "42",
            &BTreeMap::new(),
            limits,
            Cancellation::default()
        )
        .unwrap_err()
        .kind,
        ErrorKind::Resource
    );
    let mut engine = Engine::default();
    check(
        &mut engine,
        "case.ss",
        "((case-lambda (() 0) ((x) x)) 42)",
        "42",
    );
    check(
        &mut engine,
        "dynamic.ss",
        "(guard (c ((assertion-violation? c) 'caught)) (42))",
        "caught",
    );
}

#[test]
fn compilation_tools_probe_keeps_expansion_and_external_token_checks() {
    let token = Cancellation::default();
    let limits = Limits {
        instructions: 100000,
        ..Default::default()
    };
    let observed = CompilationInspector::inspect(
        "macro.ss",
        "(define-syntax m (syntax-rules () ((_ x) (+ x 1)))) (display \"body\") (m 41)",
        &BTreeMap::new(),
        limits.clone(),
        token.clone(),
    )
    .unwrap();
    assert_eq!(observed.steps().len(), 1);
    let step = &observed.steps()[0];
    assert_eq!(step.output, "(+ 41 1)");
    assert!(observed.transformer_output.is_empty());
    assert!(!observed.truncated);
    assert_eq!(
        step.invocation
            .as_ref()
            .unwrap()
            .source
            .as_ref()
            .unwrap()
            .sha256,
        observed.source_sha256
    );
    assert!(
        step.identifiers()
            .iter()
            .any(|id| id.name == "+" && id.binding_identity > 0)
    );
    token.cancel();
    assert_eq!(
        CompilationInspector::inspect(
            "cancelled.ss",
            "42",
            &BTreeMap::new(),
            limits,
            token.clone()
        )
        .unwrap_err()
        .kind,
        ErrorKind::Cancelled
    );
    token
        .shared_flag()
        .store(false, std::sync::atomic::Ordering::Release);
    let mut engine = Engine::default();
    let session = engine.interaction_with_cancellation(token.clone()).unwrap();
    session.evaluate("define.ss", "(define n 42)").unwrap();
    token.cancel();
    assert_eq!(
        session.start("cancel.ss", "n").unwrap_err().kind,
        ErrorKind::Cancelled
    );
    assert!(token.is_cancelled());
    token
        .shared_flag()
        .store(false, std::sync::atomic::Ordering::Release);
    assert_eq!(session.evaluate("recover.ss", "n").unwrap().values, ["42"]);
}

#[test]
fn intrinsic_probe_keeps_macro_handler_port_state_wind_and_session_reuse() {
    let mut engine = Engine::default();
    assert_eq!(engine.evaluate_named("macro.ss", "(import (for (rnrs) run expand)) (define-syntax answer (lambda (s) (guard (c ((implementation-restriction-violation? c) #'42)) (expt 2 18446744073709551616) #'0))) (answer)").unwrap().values, ["42"]);
    check(
        &mut engine,
        "intrinsic-probe.ss",
        "(define p (open-bytevector-input-port #vu8(65))) (and (guard (c ((assertion-violation? c) #t)) (get-bytevector-n p -1) #f) (equal? (get-bytevector-n p (expt 2 100)) #vu8(65)) (eof-object? (get-u8 p)))",
        "#t",
    );
    check(
        &mut engine,
        "intrinsic-probe.ss",
        "(define trace '()) (define result (guard (c ((implementation-restriction-violation? c) 'restriction)) (dynamic-wind (lambda () (set! trace (cons 'before trace))) (lambda () (expt 2 18446744073709551616)) (lambda () (set! trace (cons 'after trace)))))) (list result trace)",
        "(restriction (after before))",
    );
    let session = engine.interaction().unwrap();
    session.evaluate("init.ss", "(define n 40)").unwrap();
    assert_eq!(
        session
            .evaluate("limit.ss", "(expt 2 18446744073709551616)")
            .unwrap_err()
            .kind,
        ErrorKind::Restriction
    );
    assert_eq!(
        session.evaluate("next.ss", "(+ n 2)").unwrap().values,
        ["42"]
    );
}

#[test]
fn control_depth_probe_keeps_every_original_5000_level_shape() {
    let mut engine = Engine::default();
    for (body, expected) in [
        (
            "(let loop ((n 5000)) (if (zero? n) 0 (+ 1 (loop (- n 1)))))",
            "5000",
        ),
        (
            "(let loop ((n 5000)) (if (zero? n) (raise-continuable 42) (with-exception-handler (lambda (c) c) (lambda () (loop (- n 1))))))",
            "42",
        ),
        (
            "(let ((entered 0) (left 0)) (let loop ((n 5000)) (unless (zero? n) (dynamic-wind (lambda () (set! entered (+ entered 1))) (lambda () (loop (- n 1))) (lambda () (set! left (+ left 1)))))) (list entered left))",
            "(5000 5000)",
        ),
        (
            "(call-with-values (lambda () (let loop ((n 5000)) (if (zero? n) (values 20 22) (call-with-values (lambda () (loop (- n 1))) values)))) +)",
            "42",
        ),
        (
            "(let ((saved #f) (again #t)) (let ((answer (let loop ((n 5000)) (if (zero? n) (call/cc (lambda (k) (set! saved k) 0)) (+ 1 (loop (- n 1))))))) (if again (begin (set! again #f) (saved 42)) answer)))",
            "5042",
        ),
        (
            "(guard (c ((assertion-violation? c) 42)) (let loop ((n 5000)) (if (zero? n) (car 1) (+ 1 (loop (- n 1))))))",
            "42",
        ),
    ] {
        check(&mut engine, "depth-probe.ss", body, expected);
    }
    let mut bounded = Engine::new(EngineConfig {
        limits: Limits {
            resources: ResourceLimits {
                allocation_bytes: 16 << 20,
                source_bytes: 1 << 20,
                snapshot_bytes: 1 << 20,
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    });
    let error = bounded
        .evaluate_named(
            "depth-probe.ss",
            "(import (rnrs)) (guard (c (else 'swallowed)) (let loop () (+ 1 (loop))))",
        )
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Resource);
    assert!(error.message.contains("Allocation"));
    check(&mut bounded, "depth-probe.ss", "42", "42");
}

#[test]
fn implementation_restriction_probe_keeps_all_domain_and_maximum_length_cases() {
    let mut engine = Engine::default();
    let mut classify = |form: &str, expected: &str| {
        check(
            &mut engine,
            "restriction-probe.ss",
            &format!(
                "(guard (c ((implementation-restriction-violation? c) 'restriction) ((assertion-violation? c) 'assertion)) {form} 'success)"
            ),
            expected,
        );
    };
    for length in ["1048576", "1099511627776", "(expt 2 4096)"] {
        for constructor in ["make-vector", "make-string", "make-bytevector"] {
            classify(&format!("({constructor} {length})"), "restriction");
        }
        for constructor in ["make-eq-hashtable", "make-eqv-hashtable"] {
            classify(&format!("({constructor} {length})"), "success");
        }
        classify(
            &format!("(make-hashtable symbol-hash eq? {length})"),
            "success",
        );

        for form in [
            format!("(vector-ref '#(42) {length})"),
            format!("(string-ref \"x\" {length})"),
            format!("(bytevector-u8-ref #vu8(42) {length})"),
            format!("(list-ref '(42) {length})"),
        ] {
            classify(&form, "assertion");
        }
    }
    for invalid in ["-1", "1.0", "1/2", "#f"] {
        for constructor in [
            "make-vector",
            "make-string",
            "make-bytevector",
            "make-eq-hashtable",
        ] {
            classify(&format!("({constructor} {invalid})"), "assertion");
        }
    }
    for precision in ["1048576", "1099511627776", "(expt 2 4096)"] {
        check(
            &mut engine,
            "restriction-probe.ss",
            &format!(
                r#"(let* ((p {precision}) (s (number->string 1.5 10 p))) (and (string=? s (string-append "1.5|" (number->string p))) (eqv? (string->number s) 1.5)))"#
            ),
            "#t",
        );
    }
    check(
        &mut engine,
        "restriction-probe.ss",
        "(define h (make-eq-hashtable)) (hashtable-set! h 'key 42) (list (guard (c ((assertion-violation? c) 'assertion)) (hashtable-clear! h -1) 'wrong) (hashtable-size h) (hashtable-ref h 'key #f))",
        "(assertion 1 42)",
    );
    check(
        &mut engine,
        "restriction-probe.ss",
        "(list (vector-length (make-vector 1048575)) (string-length (make-string 1048575)) (bytevector-length (make-bytevector 1048575)))",
        "(1048575 1048575 1048575)",
    );
    let session = engine.interaction().unwrap();
    session.evaluate("init.ss", "(define n 40)").unwrap();
    assert_eq!(
        session
            .evaluate("limit.ss", "(make-vector 1048576)")
            .unwrap_err()
            .kind,
        ErrorKind::Unsupported
    );
    assert_eq!(
        session.evaluate("reuse.ss", "(+ n 2)").unwrap().values,
        ["42"]
    );
}

#[test]
fn resource_probe_keeps_two_mib_snapshot_repl_and_executor_policies() {
    use parrot_scheme_rust::{AwaitError, SchemeExecutor};
    use std::time::Duration;
    let resources = ResourceLimits {
        allocation_bytes: 2 << 20,
        source_bytes: 1 << 20,
        snapshot_bytes: 4096,
        ..Default::default()
    };
    for body in [
        "(let loop ((i 0) (kept '())) (if (= i 10000) i (loop (+ i 1) (cons (call/cc (lambda (k) k)) kept))))",
        "(let ((k #f) (n 0)) (call/cc (lambda (c) (set! k c))) (set! n (+ n 1)) (if (< n 10000) (k #f) n))",
    ] {
        let mut engine = Engine::new(EngineConfig {
            limits: Limits {
                resources,
                ..Default::default()
            },
            ..Default::default()
        });
        let error = engine
            .evaluate_named("continuation.ss", &format!("(import (rnrs)) {body}"))
            .unwrap_err();
        assert_eq!(error.kind, ErrorKind::Resource);
        assert!(error.message.contains("snapshot"));
    }
    let mut engine = Engine::new(EngineConfig {
        limits: Limits {
            resources: ResourceLimits {
                source_bytes: 100,
                snapshot_bytes: 1 << 20,
                ..resources
            },
            ..Default::default()
        },
        ..Default::default()
    });
    let session = engine.interaction().unwrap();
    let initial = session.resources().unwrap().source_bytes;
    let mut accepted = 0;
    while accepted < 100 {
        match session.evaluate("repl", "42") {
            Ok(_) => accepted += 1,
            Err(error) => {
                assert_eq!(error.kind, ErrorKind::Resource);
                assert!(error.message.contains("Source"));
                break;
            }
        }
    }
    assert_eq!(accepted, (100 - initial) / 2);
    assert_eq!(session.resources().unwrap().source_bytes, 100);
    let executor = SchemeExecutor::new(
        EngineConfig {
            limits: Limits {
                resources: ResourceLimits {
                    snapshot_bytes: 0,
                    ..resources
                },
                ..Default::default()
            },
            ..Default::default()
        },
        16,
        4,
        4096,
    )
    .unwrap();
    match executor
        .submit("(call/cc (lambda (k) 42))")
        .unwrap()
        .wait(Duration::from_secs(5))
        .unwrap_err()
    {
        AwaitError::Failure(error) => assert_eq!(error.kind, ErrorKind::Resource),
        other => panic!("{other:?}"),
    }
    let next = executor
        .submit("42")
        .unwrap()
        .wait(Duration::from_secs(5))
        .unwrap();
    assert_eq!(next.values, ["42"]);
    assert!(next.resources.allocation_bytes > 0);
    executor.close();
    assert!(executor.await_termination(Duration::from_secs(5)).unwrap());
    assert!(executor.termination_failure().is_none());
}

#[test]
fn work_probe_keeps_macro_foreign_values_and_executor_isolation() {
    use parrot_scheme_rust::{
        AwaitError, Datum, NativeFunction, NativeLibrary, Number, SchemeExecutor,
    };
    use std::time::Duration;
    let limits = Limits {
        resources: ResourceLimits {
            allocation_bytes: 32 << 20,
            source_bytes: 1 << 20,
            snapshot_bytes: 1 << 20,
            work_units: 20000,
        },
        ..Default::default()
    };
    let library = NativeLibrary::new(
        "work input",
        vec![1],
        BTreeMap::from([
            (
                "text".into(),
                NativeFunction::new(0, 0, |context, _| {
                    Ok(vec![context.import(&Datum::String("x".repeat(10000)))?])
                })
                .unwrap(),
            ),
            (
                "number".into(),
                NativeFunction::new(0, 0, |context, _| {
                    Ok(vec![context.import(&Datum::Number(Number::Exact(
                        num_rational::BigRational::from_integer(
                            num_bigint::BigInt::from(1) << 10000,
                        ),
                    )))?])
                })
                .unwrap(),
            ),
        ]),
    )
    .unwrap();
    for body in ["(string-upcase (text))", "(* (number) (number))"] {
        let mut engine = Engine::new(EngineConfig {
            limits: limits.clone(),
            native_libraries: vec![library.clone()],
            ..Default::default()
        });
        let error = engine
            .evaluate_named(
                "foreign-work.ss",
                &format!("(import (rnrs) (work input)) {body}"),
            )
            .unwrap_err();
        assert_eq!(error.kind, ErrorKind::Resource);
        assert!(error.message.contains("Work"), "{error}");
        assert_eq!(
            engine.evaluate_named("after.ss", "42").unwrap().values,
            ["42"]
        );
    }
    let mut engine = Engine::new(EngineConfig {
        limits: limits.clone(),
        ..Default::default()
    });
    let error = engine.evaluate_named("work-macro.ss", "(import (for (rnrs) run expand)) (define-syntax m (begin (let loop () (loop)) (lambda (s) #'42))) (m)").unwrap_err();
    assert_eq!(error.kind, ErrorKind::Resource);
    assert!(error.message.contains("Work"));
    let executor = SchemeExecutor::new(
        EngineConfig {
            limits,
            ..Default::default()
        },
        16,
        4,
        4096,
    )
    .unwrap();
    match executor
        .submit("(let loop () (loop))")
        .unwrap()
        .wait(Duration::from_secs(5))
        .unwrap_err()
    {
        AwaitError::Failure(error) => {
            assert_eq!(error.kind, ErrorKind::Resource);
            assert!(error.message.contains("Work"));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        executor
            .submit("42")
            .unwrap()
            .wait(Duration::from_secs(5))
            .unwrap()
            .values,
        ["42"]
    );
    executor.close();
    assert!(executor.await_termination(Duration::from_secs(5)).unwrap());
    assert!(executor.termination_failure().is_none());
}
