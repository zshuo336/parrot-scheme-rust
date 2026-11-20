use parrot_scheme_rust::{
    Cancellation, DatumReader, Engine, EngineConfig, ErrorKind, HostIo, HostIoResult, HostStream,
    Limits,
};
use std::sync::{Arc, Mutex};

struct CancelOutput {
    cancellation: Cancellation,
    after: Option<&'static str>,
    bytes: Mutex<Vec<u8>>,
}
impl HostIo for CancelOutput {
    fn read(&self, _: &mut [u8]) -> HostIoResult<usize> {
        Ok(0)
    }
    fn write(&self, _: HostStream, bytes: &[u8]) -> HostIoResult<()> {
        let mut output = self.bytes.lock().unwrap();
        output.extend_from_slice(bytes);
        if self
            .after
            .is_none_or(|target| output.as_slice() == target.as_bytes())
        {
            self.cancellation.cancel();
        }
        Ok(())
    }
    fn flush(&self, _: HostStream) -> HostIoResult<()> {
        Ok(())
    }
}
fn engine(after: Option<&'static str>, libraries: Vec<String>) -> (Engine, Arc<CancelOutput>) {
    let io = Arc::new(CancelOutput {
        cancellation: Cancellation::default(),
        after,
        bytes: Mutex::new(Vec::new()),
    });
    (
        Engine::new(EngineConfig {
            host_io: Some(io.clone()),
            library_sources: libraries,
            ..Default::default()
        }),
        io,
    )
}
const IMPORT: &str = "(import (for (rnrs) run expand)) ";
fn cancelled(
    engine: &mut Engine,
    io: &CancelOutput,
    name: &str,
    program: &str,
    budget: u64,
) -> parrot_scheme_rust::Error {
    let fiber = engine.start_with(program, budget, io.cancellation.clone(), vec![name.into()]);
    let error = match fiber {
        Err(error) => error,
        Ok(fiber) => loop {
            match fiber.run_slice(128) {
                Err(error) => break error,
                Ok(state) => assert!(
                    !state.is_terminal(),
                    "Cancelled evaluation completed successfully"
                ),
            }
        },
    };
    assert_eq!(error.kind, ErrorKind::Cancelled);
    error
}
fn reusable(engine: &mut Engine) {
    assert_eq!(
        engine.evaluate_named("valid.ss", "42").unwrap().values,
        ["42"]
    );
}
#[test]
fn pre_cancelled_input_precedes_parsing_and_macro_effects() {
    let (mut engine, io) = engine(None, vec![]);
    io.cancellation.cancel();
    for source in [
        "(".to_string(),
        format!("{IMPORT}(define-syntax m (begin (display \"unexpected\") (lambda (s) #'42))) (m)"),
    ] {
        let error = cancelled(&mut engine, &io, "cancelled.ss", &source, 1000);
        assert_eq!(error.span.unwrap().name, "cancelled.ss");
    }
    assert!(io.bytes.lock().unwrap().is_empty());
    reusable(&mut engine);
}
#[test]
fn cancellation_during_transformer_initialization_stops_vm() {
    let (mut engine, io) = engine(Some("initializing"), vec![]);
    cancelled(
        &mut engine,
        &io,
        "initialize.ss",
        &format!(
            "{IMPORT}(define-syntax m (begin (display \"initializing\") (let loop () (loop)))) (m)"
        ),
        1000,
    );
    assert_eq!(*io.bytes.lock().unwrap(), b"initializing");
    reusable(&mut engine);
}
#[test]
fn cancellation_during_transformer_application_stops_vm() {
    let (mut engine, io) = engine(None, vec![]);
    cancelled(
        &mut engine,
        &io,
        "apply.ss",
        &format!(
            "{IMPORT}(define-syntax m (lambda (s) (display \"applying\") (let loop () (loop)))) (m)"
        ),
        1000,
    );
    reusable(&mut engine);
}
#[test]
fn runtime_environment_cannot_catch_or_continue_cancelled_compilation() {
    let library = "(library (late) (export m) (import (rnrs)) (define-syntax m (begin (display \"compiling\") (display \"unexpected\") (lambda (s) #'42))))";
    let (mut engine, io) = engine(Some("compiling"), vec![library.into()]);
    cancelled(
        &mut engine,
        &io,
        "environment.ss",
        "(import (rnrs) (rnrs eval)) (guard (c (else (display \"caught\"))) (environment '(late))) (display \"runtime\")",
        10000,
    );
    assert_eq!(*io.bytes.lock().unwrap(), b"compiling");
}
#[test]
fn nested_expansion_eval_inherits_uncatchable_cancellation() {
    let library = "(library (inner) (export m) (import (rnrs)) (define-syntax m (lambda (s) (display \"cancel\") (let loop () (loop)))))";
    let (mut engine, io) = engine(None, vec![library.into()]);
    cancelled(
        &mut engine,
        &io,
        "nested.ss",
        "(import (rnrs) (for (rnrs eval) run expand)) (define-syntax outer (lambda (s) (guard (c (else #'0)) (eval '(m) (environment '(rnrs) '(inner)))))) (outer)",
        10000,
    );
    assert_eq!(*io.bytes.lock().unwrap(), b"c");
    reusable(&mut engine);
}
#[test]
fn pre_cancelled_reader_rejects_empty_invalid_utf8_and_incomplete_input() {
    for bytes in [b"".as_slice(), &[0xed, 0xa0, 0x80], b"("] {
        let token = Cancellation::default();
        token.cancel();
        let error =
            DatumReader::from_utf8_with_cancellation("reader.ss", bytes, Limits::default(), token)
                .err()
                .unwrap();
        assert_eq!(error.kind, ErrorKind::Cancelled);
        assert_eq!(error.span.unwrap().name, "reader.ss");
    }
}

#[test]
fn custom_port_callback_observes_cancellation_before_mutation_and_return() {
    let (mut engine, io) = engine(None, vec![]);
    cancelled(
        &mut engine,
        &io,
        "cancel.ss",
        "(import (rnrs)) (define p (make-custom-binary-input-port \"in\" (lambda (b s n) (display \"cancel\") (bytevector-u8-set! b s 9) 1) #f #f #f)) (get-u8 p)",
        100000,
    );
}
