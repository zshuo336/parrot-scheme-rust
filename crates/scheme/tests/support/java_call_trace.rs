use parrot_scheme_rust::{CallTrace, Engine, EngineConfig, ErrorKind, Limits, Vm};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

#[derive(Default)]
struct RecoveryIo {
    output: Mutex<Vec<u8>>,
    recovered: AtomicUsize,
}
impl parrot_scheme_rust::HostIo for RecoveryIo {
    fn read(&self, _: &mut [u8]) -> parrot_scheme_rust::HostIoResult<usize> {
        Ok(0)
    }
    fn write(
        &self,
        _: parrot_scheme_rust::HostStream,
        bytes: &[u8],
    ) -> parrot_scheme_rust::HostIoResult<()> {
        self.output.lock().unwrap().extend_from_slice(bytes);
        Ok(())
    }
    fn flush(&self, _: parrot_scheme_rust::HostStream) -> parrot_scheme_rust::HostIoResult<()> {
        // The cleanup callback runs on the failing VM's thread with its own ledger.
        assert_eq!(
            Vm::default()
                .eval("(string-length (make-string 1000 #\\a))")
                .unwrap()
                .values,
            ["1000"]
        );
        self.recovered.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

#[test]
fn captures_real_calls_and_consumed_sites_without_debugger_state() {
    let source = "(define (leaf x) (car 1))\n(define (middle) (+ 1 (leaf 7)))\n(middle)";
    let error = Vm::default().eval_named("calls.ss", source).unwrap_err();
    let trace = error.call_trace();
    assert_eq!(trace.frames().len(), 2);
    assert!(trace.frames()[0].procedure.starts_with("leaf"));
    assert_eq!(trace.frames()[0].span.text().unwrap(), Some("(car 1)"));
    assert!(trace.frames()[1].procedure.starts_with("middle"));
    assert_eq!(trace.frames()[1].span.text().unwrap(), Some("(leaf 7)"));
    assert!(!trace.truncated());
    let detached = trace.clone();
    assert_eq!(&detached, trace);
}

#[test]
fn tail_recursion_discards_history_and_non_tail_trace_is_bounded() {
    let error = Vm::default()
        .eval_named(
            "tail.ss",
            "(let recur ((n 100000)) (if (zero? n) (car 1) (recur (- n 1))))",
        )
        .unwrap_err();
    assert_eq!(error.call_trace().frames().len(), 1);
    assert!(!error.call_trace().truncated());
    let error = Vm::default()
        .eval_named(
            "deep.ss",
            "(let recur ((n 1000)) (if (zero? n) (car 1) (+ 1 (recur (- n 1)))))",
        )
        .unwrap_err();
    assert_eq!(error.call_trace().frames().len(), CallTrace::LIMIT);
    assert!(error.call_trace().truncated());
}

#[test]
fn source_revisions_survive_redefinition_and_engine_close() {
    let original = "(define (f) (car 1)) (define old f)";
    let error = {
        let mut engine = Engine::default();
        let session = engine.interaction().unwrap();
        session.evaluate("same.ss", original).unwrap();
        session.evaluate("same.ss", "(define (f) 42)").unwrap();
        let error = session.evaluate("same.ss", "(+ 1 (old))").unwrap_err();
        let frames = error.call_trace().frames();
        assert_eq!(frames[0].span.source.as_ref().unwrap().content(), original);
        assert_eq!(
            frames[1].span.source.as_ref().unwrap().content(),
            "(+ 1 (old))"
        );
        assert_eq!(session.evaluate("same.ss", "(f)").unwrap().values, ["42"]);
        error
    };
    assert_eq!(
        error.call_trace().frames()[0]
            .span
            .source
            .as_ref()
            .unwrap()
            .content(),
        original
    );
}

#[test]
fn instruction_and_work_exhaustion_keep_emergency_traces_and_allow_recovery() {
    let host = Arc::new(RecoveryIo::default());
    let mut vm = Vm::new(Limits {
        instructions: 1000,
        ..Default::default()
    })
    .unwrap();
    vm.set_host_io(Some(host.clone())).unwrap();
    let error = vm
        .eval_named("budget.ss", "(let recur () (+ 1 (recur)))")
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Resource);
    assert!(!error.call_trace().frames().is_empty());
    assert!(error.call_trace().frames().len() <= CallTrace::LIMIT);
    assert!(host.recovered.load(Ordering::SeqCst) > 0);
    assert_eq!(vm.eval_named("next.ss", "42").unwrap().values, ["42"]);
    let mut limits = Limits::default();
    limits.resources.work_units = 20000;
    let mut vm = Vm::new(limits).unwrap();
    let host = Arc::new(RecoveryIo::default());
    vm.set_host_io(Some(host.clone())).unwrap();
    let error = vm
        .eval_named("work.ss", "(let recur () (recur))")
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Resource);
    assert!(error.message.contains("Work"));
    assert_eq!(error.call_trace().frames().len(), 1);
    assert!(host.recovered.load(Ordering::SeqCst) > 0);
    assert_eq!(vm.eval("42").unwrap().values, ["42"]);
}

#[test]
fn cancelled_fibers_preserve_source_without_leaking_pending_cleanup() {
    let host = Arc::new(RecoveryIo::default());
    let mut engine = Engine::new(EngineConfig {
        host_io: Some(host.clone()),
        ..Default::default()
    });
    let fiber = engine
        .start_named("cancel.ss", "(display \"ready\") (let recur () (recur))")
        .unwrap();
    for _ in 0..16 {
        if !host.output.lock().unwrap().is_empty() {
            break;
        }
        fiber.run_slice(4096).unwrap();
    }
    assert_eq!(*host.output.lock().unwrap(), b"ready");
    fiber.cancel();
    assert_eq!(fiber.run_slice(100).unwrap_err().kind, ErrorKind::Cancelled);
    assert!(fiber.is_terminal());
    let error = fiber.result().unwrap_err();
    assert_eq!(error.kind, ErrorKind::Cancelled);
    assert!(!error.call_trace().frames().is_empty());
    assert_eq!(error.call_trace().frames()[0].span.name, "cancel.ss");
    assert!(fiber.cleanup_failures().is_empty());
    assert!(host.recovered.load(Ordering::SeqCst) > 0);
    assert_eq!(engine.evaluate("42").unwrap().values, ["42"]);
}

#[test]
fn lexical_and_static_failures_have_no_invented_runtime_frames() {
    let mut vm = Vm::default();
    for source in ["(", "(if)"] {
        let error = vm.eval_named("static.ss", source).unwrap_err();
        assert!(error.call_trace().frames().is_empty());
        assert!(!error.call_trace().truncated());
        assert_eq!(
            error
                .span
                .as_ref()
                .unwrap()
                .source
                .as_ref()
                .unwrap()
                .content(),
            source
        );
    }
}
