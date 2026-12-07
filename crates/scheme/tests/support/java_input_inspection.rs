use parrot_scheme_rust::{
    Cancellation, Engine, EngineConfig, ErrorKind, HostIo, HostIoResult, HostStream, InputStatus,
    Limits, ResourceLimits, Vm,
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

#[test]
fn classifies_input_without_execution_or_bindings() {
    let output = Arc::new(Output::default());
    let mut engine = Engine::new(EngineConfig {
        host_io: Some(output.clone()),
        ..Default::default()
    });
    let session = engine.interaction().unwrap();
    for source in ["", "; comment", "#| outer #| inner |# |#", "#;42"] {
        assert_eq!(
            session.inspect_input("input.ss", source).unwrap(),
            InputStatus::Empty
        );
    }
    for source in ["(", "\"unterminated", "'", "#;", "#| comment"] {
        assert_eq!(
            session.inspect_input("input.ss", source).unwrap(),
            InputStatus::Incomplete
        );
    }
    assert_eq!(
        session
            .inspect_input("input.ss", "(display \"effect\") (define x 9)")
            .unwrap(),
        InputStatus::Complete
    );
    assert!(output.0.lock().unwrap().is_empty());
    assert!(session.evaluate("query.ss", "x").is_err());
    assert_eq!(session.evaluate("next.ss", "42").unwrap().values, ["42"]);
}

#[test]
fn malformed_input_keeps_exact_source_and_isolates_the_ledger() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    let error = session.inspect_input("input.ss", "(]").unwrap_err();
    assert_eq!(error.kind, ErrorKind::Reader);
    assert!(!error.incomplete);
    assert_eq!(
        error
            .span
            .as_ref()
            .unwrap()
            .source
            .as_ref()
            .unwrap()
            .content(),
        "(]"
    );
    session.inspect_input("input.ss", "42").unwrap();
    assert_eq!(error.span.unwrap().source.unwrap().content(), "(]");
    let unrelated = Vm::default();
    assert_eq!(unrelated.resources(), Default::default());
}

#[test]
fn comment_only_input_consumes_work_source_and_allocation() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    let before = session.resources().unwrap();
    assert_eq!(
        session.inspect_input("input.ss", ";comment").unwrap(),
        InputStatus::Empty
    );
    let after = session.resources().unwrap();
    assert!(after.work_units > before.work_units);
    assert!(after.source_bytes > before.source_bytes);
    assert!(after.allocation_bytes > before.allocation_bytes);
}

#[test]
fn repeated_previews_cannot_reset_ledger_and_new_session_recovers() {
    let mut engine = Engine::new(EngineConfig {
        limits: Limits {
            resources: ResourceLimits {
                work_units: 20000,
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    });
    let session = engine.interaction().unwrap();
    let source = format!("({}", " ".repeat(1000));
    let error = (0..100)
        .find_map(|_| session.inspect_input("preview.ss", &source).err())
        .expect("previews must exhaust work");
    assert_eq!(error.kind, ErrorKind::Resource);
    assert!(error.message.contains("Work"));
    assert_eq!(error.span.unwrap().name, "preview.ss");
    let exhausted = session.resources().unwrap();
    assert_eq!(Vm::default().resources(), Default::default());
    assert_eq!(session.resources().unwrap(), exhausted);
    session.close().unwrap();
    let fresh = engine.interaction().unwrap();
    assert_eq!(fresh.evaluate("new.ss", "42").unwrap().values, ["42"]);
}

#[test]
fn running_and_closed_sessions_reject_inspection() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    session.start("loop.ss", "(let loop () (loop))").unwrap();
    let before = session.resources().unwrap();
    assert_eq!(
        session.inspect_input("input.ss", "42").unwrap_err().kind,
        ErrorKind::State
    );
    assert_eq!(session.resources().unwrap(), before);
    session.close().unwrap();
    assert_eq!(
        session.inspect_input("input.ss", "42").unwrap_err().kind,
        ErrorKind::State
    );
}

#[test]
fn inspection_after_cancellation_keeps_bindings_and_does_not_replay() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    session.evaluate("binding.ss", "(define x 42)").unwrap();
    session.start("loop.ss", "(let loop () (loop))").unwrap();
    session.cancel().unwrap();
    assert_eq!(session.pump(100).unwrap_err().kind, ErrorKind::Cancelled);
    assert!(session.is_terminal().unwrap());
    assert_eq!(session.result().unwrap_err().kind, ErrorKind::Cancelled);
    assert_eq!(
        session.inspect_input("input.ss", "x").unwrap(),
        InputStatus::Complete
    );
    assert_eq!(session.evaluate("input.ss", "x").unwrap().values, ["42"]);
}

#[test]
fn externally_owned_cancellation_is_never_reset_by_preview() {
    let token = Cancellation::default();
    let mut vm = Vm::default();
    vm.enable_interaction().unwrap();
    vm.set_cancellation(token.clone()).unwrap();
    token.cancel();
    assert_eq!(
        vm.inspect_input("preview.ss", "42").unwrap_err().kind,
        ErrorKind::Cancelled
    );
    assert!(token.is_cancelled());
}
