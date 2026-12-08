use parrot_scheme_rust::{
    DebugMode, DebugTrace, Engine, EngineConfig, ErrorKind, FiberState, HostIo, HostIoResult,
    HostStream, Interaction,
};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Output(Mutex<Vec<u8>>);
impl HostIo for Output {
    fn read(&self, _: &mut [u8]) -> HostIoResult<usize> {
        Ok(0)
    }
    fn write(&self, _: HostStream, bytes: &[u8]) -> HostIoResult<()> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(())
    }
    fn flush(&self, _: HostStream) -> HostIoResult<()> {
        Ok(())
    }
}
fn value(session: &Interaction, source: &str) -> String {
    session
        .evaluate("test.ss", source)
        .unwrap()
        .values
        .join(" ")
}

#[test]
fn full_record_uid_registry_still_allows_fresh_types_in_the_same_session() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    value(
        &session,
        "(import (rnrs))
         (define (descriptor uid) (make-record-type-descriptor 'event #f uid #f #f '#()))
         (define first (descriptor 'first))
         (do ((i 1 (+ i 1))) ((= i 4096)) (descriptor (string->symbol (number->string i))))",
    );
    assert_eq!(
        value(
            &session,
            "(guard (c ((implementation-restriction-violation? c) #t)) (descriptor 'extra) #f)",
        ),
        "#t"
    );
    assert_eq!(
        value(
            &session,
            "(define (local value) (define-record-type item (fields x)) (item-x (make-item value)))
             (let ((a (descriptor #f)) (b (descriptor #f)))
               (list (eqv? first (descriptor 'first)) (record-type-generative? a)
                     (eqv? a b) (local 42)))",
        ),
        "(#t #t #f 42)"
    );
}

#[test]
fn temporary_eval_code_does_not_exhaust_the_interaction_unit_limit() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    assert_eq!(
        value(
            &session,
            "(define saved (eval '(lambda () 42) (environment '(only (rnrs) lambda)))) (saved)"
        ),
        "42"
    );
    let retained = session.snapshot().unwrap().units;
    assert_eq!(
        value(
            &session,
            "(let ((env (environment))) (let loop ((n 0)) (if (= n 10001) n (loop (+ n (eval 1 env))))))"
        ),
        "10001"
    );
    assert_eq!(session.snapshot().unwrap().units, retained + 1);
    assert_eq!(value(&session, "(saved)"), "42");
}

#[test]
fn cells_closures_mutable_objects_and_macros_persist_without_replay() {
    let output = Arc::new(Output::default());
    let mut engine = Engine::new(EngineConfig {
        host_io: Some(output.clone()),
        ..Default::default()
    });
    let session = engine.interaction().unwrap();
    value(
        &session,
        "(define n 1) (define box (vector 0)) (define (get x) (+ n x)) (display \"once\")",
    );
    assert_eq!(value(&session, "(get 2)"), "3");
    value(&session, "(set! n 10) (vector-set! box 0 7)");
    assert_eq!(
        value(&session, "(list (get 2) (vector-ref box 0))"),
        "(12 7)"
    );
    value(&session, "(define n 20)");
    assert_eq!(value(&session, "(get 2)"), "22");
    value(
        &session,
        "(define-syntax inc (syntax-rules () ((_ x) (+ x 1))))",
    );
    assert_eq!(value(&session, "(inc n)"), "21");
    assert!(session.syntax_bindings().unwrap().contains(&"inc".into()));
    assert_eq!(*output.0.lock().unwrap(), b"once");
}
#[test]
fn imported_library_initializes_once_and_exports_keep_identity() {
    let output = Arc::new(Output::default());
    let mut engine = Engine::new(EngineConfig {
        host_io: Some(output.clone()),
        library_sources: vec!["(library (counter) (export next) (import (rnrs)) (define n 0) (define (next) (set! n (+ n 1)) n) (display \"init\"))".into()],
        ..Default::default()
    });
    let session = engine.interaction().unwrap();
    value(&session, "(import (counter))");
    assert_eq!(value(&session, "(next)"), "1");
    value(&session, "(import (counter))");
    assert_eq!(value(&session, "(next)"), "2");
    assert_eq!(*output.0.lock().unwrap(), b"init");
}
#[test]
fn errors_budgets_cancellation_keep_effects_and_permit_new_expressions() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    value(&session, "(define n 0)");
    assert!(session.evaluate("test.ss", "(set! n 9) (car 42)").is_err());
    assert_eq!(value(&session, "n"), "9");
    assert!(session.evaluate("test.ss", "(broken").is_err());
    session.budget(100).unwrap();
    assert_eq!(
        session
            .evaluate("test.ss", "(let loop () (loop))")
            .unwrap_err()
            .kind,
        ErrorKind::Resource
    );
    assert_eq!(value(&session, "42"), "42");
    session.start("cancel.ss", "(let loop () (loop))").unwrap();
    session.cancel().unwrap();
    assert_eq!(session.pump(128).unwrap_err().kind, ErrorKind::Cancelled);
    assert_eq!(session.state().unwrap(), FiberState::Cancelled);
    assert!(session.result().is_err());
    assert_eq!(value(&session, "43"), "43");
}
#[test]
fn continuation_and_port_remain_live_across_submissions() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    value(
        &session,
        "(define saved #f) (define p #f) (define extract #f) (let-values (((out get) (open-string-output-port))) (set! p out) (set! extract get))",
    );
    assert_eq!(
        value(&session, "(call/cc (lambda (k) (set! saved k) 1))"),
        "1"
    );
    assert_eq!(value(&session, "(saved 99)"), "99");
    value(&session, "(display \"a\" p)");
    value(&session, "(display \"b\" p)");
    assert_eq!(value(&session, "(extract)"), "\"ab\"");
}
#[test]
fn sessions_are_isolated_and_closed_with_engine() {
    let mut engine = Engine::default();
    let first = engine.interaction().unwrap();
    let second = engine.interaction().unwrap();
    value(&first, "(define private 1)");
    assert!(second.evaluate("test.ss", "private").is_err());
    engine.close().unwrap();
    engine.close().unwrap();
    first.close().unwrap();
    assert_eq!(first.state().unwrap_err().kind, ErrorKind::State);
    assert!(first.start("closed.ss", "42").is_err());
}
#[test]
fn mixed_top_level_forms_do_not_relax_file_or_local_bodies() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    assert_eq!(value(&session, "(+ 1 2) (define x 2) x"), "2");
    value(&session, "(define-syntax m (syntax-rules () ((_) 10)))");
    assert_eq!(value(&session, "(m)"), "10");
    value(&session, "(define-syntax m (syntax-rules () ((_) 20)))");
    assert_eq!(value(&session, "(m)"), "20");
    assert!(
        session
            .evaluate("test.ss", "(let () 1 (define y 2) y)")
            .is_err()
    );
    assert!(engine.evaluate("1 (define y 2) y").is_err());
}
#[test]
fn starting_running_session_preserves_the_original_execution() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    session.start("first.ss", "42").unwrap();
    assert_eq!(
        session.start("second.ss", "99").unwrap_err().kind,
        ErrorKind::State
    );
    while !session.is_terminal().unwrap() {
        session.pump(128).unwrap();
    }
    assert_eq!(session.result().unwrap().values, ["42"]);
}
#[test]
fn interaction_budget_rejects_invalid_limits_without_changing_the_session() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    for budget in [0, 1_000_000_001, u64::MAX] {
        assert_eq!(session.budget(budget).unwrap_err().kind, ErrorKind::Range);
        assert_eq!(value(&session, "42"), "42");
    }
    session.budget(1_000_000_000).unwrap();
    assert_eq!(value(&session, "43"), "43");
}
#[test]
fn inspecting_many_unicode_captures_truncates_on_a_character_boundary() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    let bindings = (0..60)
        .map(|i| format!("(中{i} \"{}\")", "中😀".repeat(100)))
        .collect::<Vec<_>>()
        .join(" ");
    let references = (0..60)
        .map(|i| format!("中{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    value(
        &session,
        &format!("(define f (let ({bindings}) (lambda () (list {references}))))"),
    );
    let preview = session.inspect("f", 0).unwrap();
    assert!(preview.len() <= 16384);
    assert!(preview.contains("中"));
}
fn advance(session: &Interaction) {
    for _ in 0..10000 {
        if session.is_terminal().unwrap() || session.paused().unwrap() {
            return;
        }
        session.pump(128).unwrap();
    }
    panic!("Evaluation did not settle");
}
#[test]
fn procedure_breakpoint_and_instruction_step_preserve_locals_and_side_effects() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    value(
        &session,
        "(define count 0) (define (add x) (set! count (+ count 1)) (+ x 3))",
    );
    session
        .with_debugger(|d| d.break_procedure("add"))
        .unwrap()
        .unwrap();
    session.start("call.ss", "(add 7)").unwrap();
    advance(&session);
    assert!(session.paused().unwrap());
    assert_eq!(session.event().unwrap().operation, "CALL add");
    let before = session.event().unwrap().instructions;
    session.resume(DebugMode::Instruction).unwrap();
    advance(&session);
    assert_eq!(session.event().unwrap().instructions, before + 1);
    let snapshot = session.snapshot().unwrap();
    assert_eq!(snapshot.frames[0].environments[0]["x"], "7");
    assert_eq!(snapshot.scheduled_procedure, "none");
    assert!(snapshot.arguments.is_empty());
    assert!(session.inspect("x", 0).unwrap().contains('7'));
    assert!(
        session
            .disassemble("add")
            .unwrap()
            .iter()
            .any(|row| row.contains("SET"))
    );
    session.resume(DebugMode::Continue).unwrap();
    advance(&session);
    assert!(session.is_terminal().unwrap());
    assert_eq!(session.result().unwrap().values, ["10"]);
    assert_eq!(value(&session, "count"), "1");
}
#[test]
fn source_breakpoints_next_and_bounded_trace() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    value(&session, "(define (f x)\n (+ x 1))");
    let breakpoint = session
        .with_debugger(|d| d.break_at("call.ss", 2))
        .unwrap()
        .unwrap();
    session.start("call.ss", "(+ 2\n (f 3))").unwrap();
    advance(&session);
    assert!(session.paused().unwrap());
    assert_eq!(session.event().unwrap().source.line, 2);
    assert!(session.with_debugger(|d| d.delete(breakpoint)).unwrap());
    session.resume(DebugMode::Next).unwrap();
    advance(&session);
    assert!(session.is_terminal().unwrap() || session.event().unwrap().depth <= 1);
    if !session.is_terminal().unwrap() {
        session.resume(DebugMode::Continue).unwrap();
        advance(&session);
    }
    assert_eq!(session.result().unwrap().values, ["6"]);
    session
        .with_debugger(|d| d.trace(DebugTrace::Instructions))
        .unwrap();
    value(
        &session,
        "(let loop ((n 200)) (if (= n 0) n (loop (- n 1))))",
    );
    assert_eq!(session.with_debugger(|d| d.history().len()).unwrap(), 1024);
    assert!(
        session
            .disassemble("")
            .unwrap()
            .iter()
            .any(|row| row.contains("test.ss"))
    );
    session.with_debugger(|d| d.clear_history()).unwrap();
    assert!(session.with_debugger(|d| d.history().is_empty()).unwrap());
}
#[test]
fn debugger_identity_state_and_logical_units_are_observable() {
    let mut engine = Engine::default();
    let mut other = Engine::default();
    let first = engine.interaction().unwrap();
    let second = engine.interaction().unwrap();
    let third = other.interaction().unwrap();
    let initial = first.snapshot().unwrap();
    assert!(!initial.engine.is_empty() && !initial.fiber.is_empty());
    assert_eq!(initial.engine, second.snapshot().unwrap().engine);
    assert_ne!(initial.fiber, second.snapshot().unwrap().fiber);
    assert_ne!(initial.engine, third.snapshot().unwrap().engine);
    assert_eq!(initial.state, "SUCCEEDED");
    assert_eq!(
        (initial.units, initial.operations, initial.cleanup_failures),
        (1, 0, 0)
    );
    first
        .start("state.ss", "(define (f x) (+ x 1)) 42")
        .unwrap();
    let ready = first.snapshot().unwrap();
    assert_eq!(ready.state, "READY");
    assert_eq!(ready.units, 2);
    advance(&first);
    let completed = first.snapshot().unwrap();
    assert_eq!(completed.state, "SUCCEEDED");
    assert_eq!(completed.engine, initial.engine);
    assert_eq!(completed.fiber, initial.fiber);
    value(&first, "43");
    assert_eq!(first.snapshot().unwrap().units, 3);
}

#[test]
fn debugger_units_count_submissions_and_unique_library_dependencies() {
    let mut engine = Engine::new(EngineConfig {
        library_sources: vec![
            "(library (counter) (export next) (import (rnrs)) (define (next) 42))".into(),
        ],
        ..Default::default()
    });
    let session = engine.interaction().unwrap();
    value(&session, "(import (counter)) (next)");
    assert_eq!(session.snapshot().unwrap().units, 3);
    value(&session, "(import (counter)) (next)");
    assert_eq!(session.snapshot().unwrap().units, 4);
    value(
        &session,
        "(import (rnrs eval)) (eval '(+ 1 2) (environment '(rnrs)))",
    );
    assert_eq!(session.snapshot().unwrap().units, 5);
}

#[test]
fn debugger_operations_include_immediate_async_calls_and_cleanup_failures() {
    use parrot_scheme_rust::{
        Datum, Error, HostOutcome, NativeFunction, NativeLibrary, Number, PendingToken,
    };
    use std::{collections::BTreeMap, time::Duration};
    let pending = Arc::new(Mutex::new(None::<PendingToken>));
    let reference = pending.clone();
    let done = NativeFunction::asynchronous(0, 0, |context, _| {
        Ok(HostOutcome::Done(vec![context.integer(42)?]))
    })
    .unwrap();
    let wait = NativeFunction::asynchronous(0, 0, move |context, _| {
        let token = context.pending(
            Duration::from_secs(10),
            || Ok(()),
            || Err(Error::new(ErrorKind::Host, "cleanup")),
        )?;
        *reference.lock().unwrap() = Some(token.clone());
        Ok(HostOutcome::Pending(token))
    })
    .unwrap();
    let library = NativeLibrary::new(
        "debug host",
        vec![1],
        BTreeMap::from([("done".into(), done), ("wait".into(), wait)]),
    )
    .unwrap();
    let mut engine = Engine::new(EngineConfig {
        native_libraries: vec![library],
        ..Default::default()
    });
    let session = engine.interaction().unwrap();
    value(&session, "(import (debug host)) (done)");
    assert_eq!(session.snapshot().unwrap().operations, 1);
    session.start("wait.ss", "(wait)").unwrap();
    for _ in 0..100 {
        if session.state().unwrap() == FiberState::Waiting {
            break;
        }
        session.pump(128).unwrap();
    }
    let waiting = session.snapshot().unwrap();
    assert_eq!(waiting.state, "WAITING");
    assert_eq!((waiting.operations, waiting.cleanup_failures), (2, 0));
    assert!(waiting.pending.starts_with("remaining-nanos="));
    let token = pending.lock().unwrap().clone().unwrap();
    assert_eq!(token.operation_id(), 2);
    assert!(
        token
            .succeed(vec![Datum::Number(Number::integer(9))])
            .unwrap()
    );
    assert_eq!(session.pump(128).unwrap_err().kind, ErrorKind::Host);
    let failure = session.snapshot().unwrap();
    assert_eq!(failure.cleanup_failures, 1);
    assert_eq!(failure.event.operation, "ERROR");
    assert_eq!(
        session.start("reuse.ss", "42").unwrap_err().kind,
        ErrorKind::State
    );
    let rejected = session.snapshot().unwrap();
    assert_eq!(rejected.cleanup_failures, failure.cleanup_failures);
    assert_eq!(rejected.event.source, failure.event.source);
    assert_eq!(rejected.failure, failure.failure);
}

#[test]
fn debugger_invalid_frame_and_nonclosure_disassembly_are_rejected() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    value(&session, "(define x 42)");
    assert_eq!(session.inspect("x", 1).unwrap_err().kind, ErrorKind::Range);
    for name in ["missing", "x", "+"] {
        assert!(session.disassemble(name).is_err(), "{name}");
    }
    assert_eq!(value(&session, "x"), "42");
}

#[test]
fn debugger_snapshots_bound_frames_and_locals_and_report_all_truncation() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    assert!(
        session
            .evaluate(
                "deep.ss",
                "(let loop ((n 135)) (if (= n 0) (car 1) (+ 1 (loop (- n 1)))))"
            )
            .is_err()
    );
    let deep = session.snapshot().unwrap();
    assert_eq!(deep.frames.len(), 128);
    assert!(deep.truncated);
    assert_eq!(deep.event.operation, "ERROR");
    assert_eq!(deep.frames[0].source.text().unwrap(), Some("(car 1)"));
    let names = (0..130).map(|i| format!("x{i} ")).collect::<String>();
    let arguments = (0..130).map(|i| format!(" {i}")).collect::<String>();
    let error = session
        .evaluate(
            "locals.ss",
            &format!("((lambda ({names}) (car 1)){arguments})"),
        )
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Type);
    let locals = session.snapshot().unwrap();
    assert!(locals.truncated);
    assert!(
        locals.frames[0]
            .environments
            .iter()
            .any(|scope| scope.len() == 128)
    );
    assert!(
        locals
            .frames
            .iter()
            .flat_map(|frame| &frame.environments)
            .all(|scope| scope.len() <= 128)
    );
}

#[test]
fn debugger_binding_restrictions_match_jvm_before_execution() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    for form in ["let", "let*", "letrec", "letrec*"] {
        let bindings = (0..128).map(|i| format!("(x{i} {i})")).collect::<String>();
        if form != "let*" {
            assert_eq!(
                value(&session, &format!("({form} ({bindings}) x127)")),
                "127"
            );
        } else {
            assert_eq!(value(&session, "(let* ((x 1) (y (+ x 1))) y)"), "2");
        }
        let error = session
            .evaluate(
                "rejected.ss",
                &format!("({form} ({bindings}(extra 128)) extra)"),
            )
            .unwrap_err();
        assert_eq!(error.kind, ErrorKind::Restriction, "{form}: {error}");
        assert_eq!(value(&session, "42"), "42");
    }
}

#[test]
fn debugger_entry_pause_survives_submission_until_explicit_resume() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    value(&session, "(define ticks 0)");
    for expected in ["1", "2"] {
        session.with_debugger(|debugger| debugger.pause()).unwrap();
        session
            .start("paused.ss", "(set! ticks (+ ticks 1)) ticks")
            .unwrap();
        assert!(session.paused().unwrap());
        let instructions = session.snapshot().unwrap().instructions;
        for _ in 0..3 {
            assert_eq!(session.pump(1).unwrap(), FiberState::Ready);
            assert!(session.paused().unwrap());
            assert_eq!(session.snapshot().unwrap().instructions, instructions);
        }
        session.resume(DebugMode::Continue).unwrap();
        while !session.is_terminal().unwrap() {
            session.pump(128).unwrap();
        }
        assert_eq!(session.result().unwrap().values, [expected]);
    }
    assert_eq!(value(&session, "ticks"), "2");
}

#[test]
fn debugger_clear_history_preserves_current_instruction_deduplication() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    session.start("trace.ss", "(+ 40 2)").unwrap();
    session
        .with_debugger(|debugger| {
            debugger.trace(DebugTrace::Instructions);
            debugger.break_at("trace.ss", 1).unwrap();
        })
        .unwrap();
    session.pump(1).unwrap();
    assert!(session.paused().unwrap());
    assert_eq!(session.with_debugger(|d| d.history().len()).unwrap(), 1);
    let instructions = session.snapshot().unwrap().instructions;
    session.with_debugger(|d| d.clear_history()).unwrap();
    for _ in 0..3 {
        session.pump(1).unwrap();
        assert!(session.paused().unwrap());
        assert!(session.with_debugger(|d| d.history().is_empty()).unwrap());
    }
    session.resume(DebugMode::Continue).unwrap();
    session.pump(1).unwrap();
    assert!(session.snapshot().unwrap().instructions > instructions);
    assert!(session.with_debugger(|d| d.history().is_empty()).unwrap());
    session
        .with_debugger(|debugger| {
            debugger.clear_breakpoints();
            debugger.trace(DebugTrace::Off);
        })
        .unwrap();
    while !session.is_terminal().unwrap() {
        session.pump(128).unwrap();
    }
    assert_eq!(session.result().unwrap().values, ["42"]);
    assert_eq!(value(&session, "(+ 40 3)"), "43");
}

#[test]
fn debugger_cancel_while_paused_releases_pause_and_preserves_failure_snapshot() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    value(&session, "(define ticks 0)");
    for _ in 0..2 {
        session.with_debugger(|debugger| debugger.pause()).unwrap();
        session
            .start("cancelled.ss", "(set! ticks (+ ticks 1))")
            .unwrap();
        assert!(session.paused().unwrap());
        session.cancel().unwrap();
        assert_eq!(session.pump(1).unwrap_err().kind, ErrorKind::Cancelled);
        assert!(!session.paused().unwrap());
        assert!(
            session
                .with_debugger(|d| d.failure_snapshot().is_some())
                .unwrap()
        );
        assert_eq!(value(&session, "ticks"), "0");
        assert!(
            session
                .with_debugger(|d| d.failure_snapshot().is_none())
                .unwrap()
        );
    }
    assert_eq!(value(&session, "(+ 40 2)"), "42");
}

#[test]
fn trace_instruction_identities_survive_submission_resets() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    session
        .with_debugger(|d| d.trace(DebugTrace::Instructions))
        .unwrap();
    let mut previous = None;
    for source in [
        "(let loop ((n 200)) (if (= n 0) 41 (loop (- n 1))))",
        "42",
        "43",
    ] {
        value(&session, source);
        let events = session.with_debugger(|d| d.history().clone()).unwrap();
        assert!(
            events
                .iter()
                .zip(events.iter().skip(1))
                .all(|(a, b)| a.instructions < b.instructions)
        );
        if let Some(previous) = previous {
            assert!(events.front().unwrap().instructions > previous);
        }
        previous = events.back().map(|event| event.instructions);
        assert!(session.snapshot().unwrap().instructions > previous.unwrap());
        session.with_debugger(|d| d.clear_history()).unwrap();
    }
    session.budget(100).unwrap();
    assert_eq!(
        session
            .evaluate("budget.ss", "(let loop () (loop))")
            .unwrap_err()
            .kind,
        ErrorKind::Resource
    );
    assert_eq!(value(&session, "44"), "44");
}

#[test]
fn alias_arguments_captured_closures_and_hashtables_are_inspectable() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    value(
        &session,
        "(define (f x) (+ x 1)) (define alias f) (define adder ((lambda (captured) (lambda (x) (+ captured x))) 9)) (define h (make-eq-hashtable)) (hashtable-set! h 'answer 42)",
    );
    assert!(
        session
            .inspect("adder", 0)
            .unwrap()
            .contains("captured = 9")
    );
    assert!(session.inspect("h", 0).unwrap().contains("key[0]"));
    assert!(session.inspect("h", 0).unwrap().contains("42"));
    session
        .with_debugger(|d| d.break_procedure("alias"))
        .unwrap()
        .unwrap();
    session.start("alias.ss", "(alias 5)").unwrap();
    advance(&session);
    assert!(session.paused().unwrap());
    assert_eq!(session.snapshot().unwrap().arguments, ["5"]);
    session.resume(DebugMode::Continue).unwrap();
    advance(&session);
    assert_eq!(session.result().unwrap().values, ["6"]);
}
#[test]
fn next_and_finish_preserve_actual_frames() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    value(&session, "(define (f x) (+ x 1))");
    session
        .with_debugger(|d| d.break_procedure("f"))
        .unwrap()
        .unwrap();
    session.start("next.ss", "(+ 2 (f 3))").unwrap();
    advance(&session);
    assert_eq!(session.snapshot().unwrap().frames.len(), 1);
    assert_eq!(session.event().unwrap().depth, 1);
    session.with_debugger(|d| d.clear_breakpoints()).unwrap();
    session.resume(DebugMode::Next).unwrap();
    advance(&session);
    assert!(
        session.is_terminal().unwrap()
            || session
                .snapshot()
                .unwrap()
                .frames
                .iter()
                .all(|f| f.procedure != "f")
    );
    if !session.is_terminal().unwrap() {
        session.resume(DebugMode::Continue).unwrap();
        advance(&session);
    }
    assert_eq!(session.result().unwrap().values, ["6"]);
    session
        .with_debugger(|d| d.break_procedure("f"))
        .unwrap()
        .unwrap();
    session.start("finish.ss", "(+ 2 (f 3))").unwrap();
    advance(&session);
    session.with_debugger(|d| d.clear_breakpoints()).unwrap();
    session.resume(DebugMode::Instruction).unwrap();
    advance(&session);
    assert_eq!(session.snapshot().unwrap().frames[0].procedure, "f");
    assert_eq!(session.event().unwrap().depth, 2);
    session.resume(DebugMode::Finish).unwrap();
    advance(&session);
    assert_eq!(session.event().unwrap().depth, 1);
    assert!(
        session
            .snapshot()
            .unwrap()
            .frames
            .iter()
            .all(|f| f.procedure != "f")
    );
    session.resume(DebugMode::Continue).unwrap();
    advance(&session);
    assert_eq!(session.result().unwrap().values, ["6"]);
}
#[test]
fn recursive_breakpoints_and_tail_next_do_not_repeat_stops() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    value(&session, "(define (f n) (if (= n 0) 0 (f (- n 1))))");
    session
        .with_debugger(|d| d.break_procedure("f"))
        .unwrap()
        .unwrap();
    session.start("recursive.ss", "(f 3)").unwrap();
    let mut stops = 0;
    while !session.is_terminal().unwrap() {
        advance(&session);
        if session.paused().unwrap() {
            stops += 1;
            session.resume(DebugMode::Continue).unwrap();
        }
        assert!(
            stops <= 4,
            "Breakpoint repeated on an unchanged instruction"
        );
    }
    assert_eq!(stops, 4);
    session
        .with_debugger(|d| {
            d.clear_breakpoints();
            d.break_procedure("f")
        })
        .unwrap()
        .unwrap();
    session.start("tail-next.ss", "(f 3)").unwrap();
    advance(&session);
    assert!(session.event().unwrap().tail_call);
    session.with_debugger(|d| d.clear_breakpoints()).unwrap();
    session.resume(DebugMode::Next).unwrap();
    advance(&session);
    assert!(session.is_terminal().unwrap());
    assert_eq!(session.result().unwrap().values, ["0"]);
}
#[test]
fn failures_and_cyclic_values_have_bounded_snapshots() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    value(&session, "(define p (cons 1 '())) (set-cdr! p p)");
    assert!(session.inspect("p", 0).unwrap().contains("#ref"));
    assert!(!session.snapshot().unwrap().globals.is_empty());
    assert!(session.evaluate("failure.ss", "(car 42)").is_err());
    assert!(!session.snapshot().unwrap().frames.is_empty());
    assert!(
        session
            .snapshot()
            .unwrap()
            .failure
            .contains("Expected pair")
    );
}
#[test]
fn imported_renames_are_visible_in_snapshots_and_inspection() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    value(&session, "(import (rename (only (rnrs base) +) (+ plus)))");
    assert!(session.snapshot().unwrap().globals.contains_key("plus"));
    assert!(session.inspect("plus", 0).unwrap().contains("procedure"));
    assert_eq!(value(&session, "(plus 1 2)"), "3");
}
#[test]
fn previews_bound_huge_cyclic_vectors_strings_and_numbers() {
    use parrot_scheme_rust::{Datum, Limits, Number, Vm};
    let mut vm = Vm::new(Limits {
        heap_objects: 250_000,
        number_bits: 2_000_000,
        ..Default::default()
    })
    .unwrap();
    let vector = vm
        .import_value(
            &Datum::Vector(vec![Datum::Number(Number::integer(7)); 100_000]),
            true,
        )
        .unwrap();
    vm.set_vector_ref(&vector, 0, &vector).unwrap();
    let preview = vm.debug_preview(&vector).unwrap();
    assert!(preview.contains("#<ref:"));
    assert!(preview.len() <= 512);
    let string = vm
        .import_value(&Datum::String("a".repeat(100_000)), true)
        .unwrap();
    assert!(vm.debug_preview(&string).unwrap().len() <= 512);
    let integer = vm
        .import_value(
            &Datum::Number(Number::Exact(num_rational::BigRational::from_integer(
                num_bigint::BigInt::from(1) << 1_000_000,
            ))),
            false,
        )
        .unwrap();
    assert!(vm.debug_preview(&integer).unwrap().contains("bits="));
}

fn inspector_observation(name: &str, text: &str) {
    let hex = text
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    println!("\nOBS\t{name}\t{hex}");
}

#[test]
fn compiler_nesting_synthetic_forms_preserve_acceptance_and_recovery() {
    // 上限属于这些具体包装，来自冻结JVM；不能推广为任意程序的语法层数。
    for (name, wrapper, accepted) in [
        ("begin", "(begin %s)", 128),
        ("if", "(if #t %s 0)", 128),
        ("lambda", "((lambda () %s))", 63),
        ("let", "(let () %s)", 85),
        ("let*", "(let* () %s)", 85),
        ("letrec", "(letrec () %s)", 63),
        ("letrec*", "(letrec* () %s)", 51),
        ("let-values", "(let-values () %s)", 63),
        ("let*-values", "(let*-values () %s)", 85),
        ("cond", "(cond (#t %s))", 64),
        ("case", "(case 1 ((1) %s))", 63),
        ("when", "(when #t %s)", 85),
        ("unless", "(unless #f %s)", 85),
        ("do", "(do () (#t %s))", 42),
        ("guard", "(guard (c (else 0)) %s)", 31),
    ] {
        let mut vm = parrot_scheme_rust::Vm::default();
        let mut observations = Vec::new();
        for count in [
            1, 20, 31, 32, 33, 34, 40, 41, 42, 43, 50, 51, 52, 60, 62, 63, 64, 65, 80, 83, 84, 85,
            86, 100, 120, 125, 127, 128, 129,
        ] {
            eprintln!("NESTING {name}:{count}");
            let mut source = "42".to_string();
            for _ in 0..count {
                source = wrapper.replace("%s", &source);
            }
            let result = match vm.eval(&format!("(import (rnrs)) {source}")) {
                Ok(outcome) => {
                    assert_eq!(outcome.values, ["42"], "{name}:{count}");
                    "42".to_string()
                }
                Err(error) => error.kind.code().to_string(),
            };
            assert_eq!(
                result,
                if count <= accepted {
                    "42"
                } else {
                    "restriction"
                },
                "{name}:{count}"
            );
            observations.push(format!("{count}={result}"));
            assert_eq!(vm.eval("42").unwrap().values, ["42"]);
        }
        inspector_observation(name, &observations.join(","));
    }
}

#[test]
fn compiler_depth_binding_matrices_preserve_acceptance_and_recovery() {
    for kind in [
        "let",
        "let*",
        "letrec",
        "letrec*",
        "let loop",
        "let-values",
        "let*-values",
    ] {
        let mut vm = parrot_scheme_rust::Vm::default();
        let mut results = Vec::new();
        for count in [
            0, 1, 40, 41, 42, 62, 63, 64, 82, 83, 84, 125, 126, 127, 128, 129,
        ] {
            let bindings: String = (0..count)
                .map(|i| {
                    if kind.ends_with("values") {
                        format!("((x{i}) (values 0))")
                    } else {
                        format!("(x{i} 0)")
                    }
                })
                .collect();
            let source = format!("(import (rnrs)) ({kind} ({bindings}) 42)");
            let result = match vm.eval(&source) {
                Ok(outcome) => {
                    assert_eq!(outcome.values, ["42"]);
                    "42".to_string()
                }
                Err(error) => error.kind.code().to_string(),
            };
            let restricted = match kind {
                "let" | "letrec" | "letrec*" => count > 128,
                "let*" | "let*-values" => count >= 127,
                "let-values" => count >= 126,
                "let loop" => false,
                _ => unreachable!(),
            };
            assert_eq!(
                result,
                if restricted { "restriction" } else { "42" },
                "{kind}: {count}"
            );
            results.push(format!("{count}={result}"));
            assert_eq!(vm.eval("42").unwrap().values, ["42"]);
        }
        inspector_observation(&kind.replace(' ', "_"), &results.join(","));
    }
}

#[test]
fn compiler_depth_sequential_phase_and_capture_semantics() {
    let transformer = "(define-syntax step (let ((n 0)) (lambda (stx) (set! n (+ n 1)) (datum->syntax #'step n))))";
    let cases = [
        (format!("{transformer} (let* ((a (step)) (b (step))) (list a b (step)))"), "(3 2 1)"),
        (format!("{transformer} (let*-values (((a) (values (step))) ((b) (values (step)))) (list a b (step)))"), "(1 2 3)"),
        (format!("{transformer} (let-values (((a) (values (step))) ((b) (values (step)))) (list a b (step)))"), "(1 2 3)"),
        ("(let* ((x 1) (read (lambda () x)) (x 9)) (list (read) x))".into(), "(1 9)"),
        ("(let*-values (((x . r) (values 1 2 3)) ((read) (values (lambda () (cons x r)))) ((x . r) (values 9 8))) (list (read) x r))".into(), "((1 2 3) 9 (8))"),
        ("(let ((saved #f) (again #t)) (let* ((x (call/cc (lambda (k) (set! saved k) 1))) (y (+ x 10))) (if again (begin (set! again #f) (saved 2)) (list x y))))".into(), "(2 12)"),
    ];
    let mut observations = Vec::new();
    for (source, expected) in cases {
        let outcome = parrot_scheme_rust::Vm::default()
            .eval(&format!("(import (rnrs)) {source}"))
            .unwrap();
        assert_eq!(outcome.values, [expected]);
        observations.push(expected);
    }
    inspector_observation("sequential-semantics", &observations.join(";"));
}

#[test]
fn inspector_scalar_previews_match_utf16_and_large_number_boundaries() {
    use num_bigint::BigInt;
    use num_rational::BigRational;
    use parrot_scheme_rust::{Datum, Number, Vm};
    let mut vm = Vm::default();
    let large = BigInt::from(1u8) << 1025usize;
    for (name, datum) in [
        ("scalar-string", Datum::String("\u{1f600}".repeat(130))),
        (
            "scalar-escapes",
            Datum::String("\n\r\t\0\u{85}\u{2028}\"\\".into()),
        ),
        ("scalar-symbol-128", Datum::symbol("s".repeat(128))),
        ("scalar-symbol-129", Datum::symbol("s".repeat(129))),
        ("scalar-symbol-utf16", Datum::symbol("\u{1f600}".repeat(65))),
        (
            "scalar-positive",
            Datum::Number(Number::Exact(BigRational::from_integer(large.clone()))),
        ),
        (
            "scalar-negative-power",
            Datum::Number(Number::Exact(BigRational::from_integer(-large.clone()))),
        ),
        (
            "scalar-rational",
            Datum::Number(Number::Exact(BigRational::new(large, 3.into()))),
        ),
    ] {
        let root = vm.import_value(&datum, true).unwrap();
        let preview = vm.debug_preview(&root).unwrap();
        assert!(preview.encode_utf16().count() <= 512);
        inspector_observation(name, &preview);
    }
}

#[test]
fn inspector_graph_previews_match_reference_cycles_nodes_and_depth() {
    use parrot_scheme_rust::Vm;
    let mut vm = Vm::default();
    vm.enable_interaction().unwrap();
    for (name, source) in [
        ("graph-list", "(list 1 2 3)"),
        ("graph-dotted", "(cons 1 2)"),
        ("graph-cycle", "(define p (cons 1 '())) (set-cdr! p p) p"),
        ("graph-shared", "(vector p p)"),
        ("graph-nodes", "(make-vector 200 7)"),
        (
            "graph-depth",
            "(let loop ((n 20) (v 0)) (if (= n 0) v (loop (- n 1) (vector v))))",
        ),
        ("graph-utf16", "(make-vector 3 (make-string 128 #\\x1f600))"),
        ("graph-bytes", "(make-bytevector 65 255)"),
        ("graph-complex", "1-2i"),
    ] {
        let result = vm.eval_named(name, source).unwrap();
        let preview = vm.debug_preview(&result.objects[0]).unwrap();
        assert!(preview.encode_utf16().count() <= 512);
        inspector_observation(name, &preview);
    }
}

#[test]
fn inspector_structures_match_shared_identity_width_and_depth() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    value(&session, "(define p (cons 1 '())) (set-cdr! p p)");
    inspector_observation("inspect-cycle", &session.inspect("p", 0).unwrap());
    value(
        &session,
        "(define v (vector p p)) (define wide (make-vector 40 7)) (define deep (let loop ((n 20) (v 0)) (if (= n 0) v (loop (- n 1) (vector v)))))",
    );
    for (case, binding) in [
        ("inspect-shared", "v"),
        ("inspect-width", "wide"),
        ("inspect-depth", "deep"),
    ] {
        let text = session.inspect(binding, 0).unwrap();
        assert!(text.lines().count() <= 128);
        inspector_observation(case, &text);
    }
}

#[test]
fn inspector_records_tables_and_ports_are_read_without_accessors() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    value(
        &session,
        "(define p (cons 1 '())) (set-cdr! p p) (define-record-type (secret make-secret secret?) (opaque #t) (fields value)) (define r (make-secret p)) (define h (make-eq-hashtable)) (hashtable-set! h 'key r) (define port (open-string-input-port \"abc\"))",
    );
    for (case, binding) in [
        ("inspect-record", "r"),
        ("inspect-table", "h"),
        ("inspect-port", "port"),
    ] {
        inspector_observation(case, &session.inspect(binding, 0).unwrap());
    }
    value(&session, "(close-port port)");
    inspector_observation("inspect-closed-port", &session.inspect("port", 0).unwrap());
    value(
        &session,
        "(define calls 0) (define custom (make-custom-textual-input-port \"inspect\" (lambda (s start count) (set! calls (+ calls 1)) 0) #f #f #f)) (define text (transcoded-port (open-bytevector-input-port #vu8(65)) (native-transcoder))) (define raw (make-custom-binary-input-port \"inspect\" (lambda (s start count) (set! calls (+ calls 1)) 0) #f #f #f)) (define callback (transcoded-port raw (native-transcoder)))",
    );
    for (case, binding) in [
        ("inspect-custom-port", "custom"),
        ("inspect-transcoded-port", "text"),
        ("inspect-callback-port", "callback"),
    ] {
        inspector_observation(case, &session.inspect(binding, 0).unwrap());
    }
    assert_eq!(value(&session, "calls"), "0");
}

#[test]
fn inspector_failed_locals_survive_compile_rejection_until_successful_submit() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    value(&session, "(define x 99) (define f (lambda (x) (car x)))");
    assert_eq!(
        session.evaluate("failure.ss", "(f 42)").unwrap_err().kind,
        ErrorKind::Type
    );
    inspector_observation("inspect-failed-local", &session.inspect("x", 0).unwrap());
    let original = session.snapshot().unwrap().failure;
    assert!(session.start("syntax.ss", "(if)").is_err());
    assert_eq!(session.snapshot().unwrap().failure, original);
    inspector_observation("inspect-retained-local", &session.inspect("x", 0).unwrap());
    assert_eq!(value(&session, "42"), "42");
    inspector_observation("inspect-after-success", &session.inspect("x", 0).unwrap());
}

#[test]
fn inspector_captured_closure_and_imported_alias_disassembly_are_available() {
    let mut engine = Engine::new(EngineConfig {
        library_sources: vec![
            "(library (debug closure) (export f) (import (rnrs)) (define (f x) (+ x 1)))".into(),
        ],
        ..Default::default()
    });
    let session = engine.interaction().unwrap();
    value(
        &session,
        "(import (rename (debug closure) (f alias))) (define captured ((lambda (n) (lambda (x) (+ n x))) 9))",
    );
    assert!(session.inspect("captured", 0).unwrap().contains("n = 9"));
    assert!(!session.disassemble("alias").unwrap().is_empty());
    inspector_observation("inspect-closure-alias", "captured=9;disassembly=present");
}
#[test]
fn pending_host_operation_is_retired_once_when_interaction_closes() {
    use parrot_scheme_rust::{
        Datum, HostOutcome, NativeFunction, NativeLibrary, Number, PendingToken,
    };
    use std::{
        collections::BTreeMap,
        sync::atomic::{AtomicUsize, Ordering},
        time::Duration,
    };
    let cancels = Arc::new(AtomicUsize::new(0));
    let closes = Arc::new(AtomicUsize::new(0));
    let token = Arc::new(Mutex::new(None::<PendingToken>));
    let (c, d, t) = (cancels.clone(), closes.clone(), token.clone());
    let function = NativeFunction::asynchronous(0, 0, move |context, _| {
        let (c, d) = (c.clone(), d.clone());
        let pending = context.pending(
            Duration::from_secs(10),
            move || {
                c.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
            move || {
                d.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
        )?;
        *t.lock().unwrap() = Some(pending.clone());
        Ok(HostOutcome::Pending(pending))
    })
    .unwrap();
    let library = NativeLibrary::new(
        "repl pending",
        vec![1],
        BTreeMap::from([("wait-value".into(), function)]),
    )
    .unwrap();
    let mut engine = Engine::new(EngineConfig {
        native_libraries: vec![library],
        ..Default::default()
    });
    let session = engine.interaction().unwrap();
    session
        .start("pending.ss", "(import (repl pending)) (wait-value)")
        .unwrap();
    for _ in 0..100 {
        if session.state().unwrap() == FiberState::Waiting {
            break;
        }
        session.pump(128).unwrap();
    }
    assert_eq!(session.state().unwrap(), FiberState::Waiting);
    assert!(
        session
            .snapshot()
            .unwrap()
            .pending
            .starts_with("remaining-nanos=")
    );
    session.close().unwrap();
    session.close().unwrap();
    assert_eq!(cancels.load(Ordering::SeqCst), 1);
    assert_eq!(closes.load(Ordering::SeqCst), 1);
    assert!(
        !token
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .succeed(vec![Datum::Number(Number::integer(99))])
            .unwrap()
    );
    assert_eq!(
        session.start("closed.ss", "42").unwrap_err().kind,
        ErrorKind::State
    );
}

#[test]
fn debugger_resolves_named_breakpoints_after_hundreds_of_aliases() {
    use std::fmt::Write as _;
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    let mut definitions = String::from("(define (target x) (+ x 1))\n");
    for i in 0..300 {
        writeln!(definitions, "(define alias{i:03} target)").unwrap();
    }
    session.evaluate("setup.ss", &definitions).unwrap();
    session
        .with_debugger(|d| d.break_procedure("absent"))
        .unwrap()
        .unwrap();
    let id = session
        .with_debugger(|d| d.break_procedure("alias299"))
        .unwrap()
        .unwrap();
    // An earlier registration for the same procedure wins.
    session
        .with_debugger(|d| d.break_procedure("alias000"))
        .unwrap()
        .unwrap();
    assert_named_breakpoint(&session, id, "(target 41)");
}

#[test]
fn debugger_resolves_renamed_import_when_another_alias_calls_it() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    session.evaluate("setup.ss", "(import (rnrs) (rename (only (rnrs) car) (car imported-car))) (define invoke imported-car)").unwrap();
    let id = session
        .with_debugger(|d| d.break_procedure("imported-car"))
        .unwrap()
        .unwrap();
    assert_named_breakpoint(&session, id, "(invoke '(42))");
}

fn assert_named_breakpoint(session: &Interaction, id: u64, program: &str) {
    session.start("call.ss", program).unwrap();
    advance(session);
    assert!(session.paused().unwrap());
    session
        .with_debugger(|d| {
            assert_eq!(d.reason(), format!("breakpoint {id}"));
            d.clear_breakpoints();
        })
        .unwrap();
    session.resume(DebugMode::Continue).unwrap();
    advance(session);
    assert_eq!(session.result().unwrap().values, ["42"]);
}
