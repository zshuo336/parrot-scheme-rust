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
    assert!(session.inspect("p", 0).unwrap().contains("ref"));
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
