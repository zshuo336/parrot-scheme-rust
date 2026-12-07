use parrot_scheme_rust::{
    Cancellation, Engine, EngineConfig, Error, ErrorKind, HostIo, HostIoResult, HostOutcome,
    HostStream, InputStatus, Interaction, NativeFunction, NativeLibrary,
};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

thread_local! { static TARGET: RefCell<Option<Rc<Interaction>>> = const { RefCell::new(None) }; }

#[test]
fn native_submission_and_close_are_rejected_before_changing_idle_session() {
    for operation in [
        "start",
        "evaluate",
        "close",
        "async-start",
        "caught-evaluate",
    ] {
        let mut target = Engine::default();
        let session = Rc::new(target.interaction().unwrap());
        let initial = if operation == "close" { "42" } else { "0" };
        session
            .evaluate("init.ss", &format!("(define n {initial})"))
            .unwrap();
        TARGET.with(|slot| *slot.borrow_mut() = Some(session.clone()));
        let rejected = Arc::new(AtomicBool::new(false));
        let flag = rejected.clone();
        let call = move || {
            TARGET.with(|slot| {
                let session = slot.borrow().as_ref().unwrap().clone();
                match operation {
                    "close" => session.close(),
                    "evaluate" => session.evaluate("injected.ss", "(set! n 99)").map(|_| ()),
                    "caught-evaluate" => {
                        let error = session.evaluate("injected.ss", "(set! n 99)").unwrap_err();
                        assert_eq!(error.kind, ErrorKind::State);
                        flag.store(true, Ordering::Release);
                        Ok(())
                    }
                    _ => session.start("injected.ss", "(set! n 99)"),
                }
            })
        };
        let function = if operation == "async-start" {
            NativeFunction::asynchronous(0, 0, move |_, _| {
                call()?;
                Ok(HostOutcome::Done(vec![]))
            })
            .unwrap()
        } else {
            NativeFunction::new(0, 0, move |context, _| {
                call()?;
                Ok(vec![
                    context.import(&parrot_scheme_rust::Datum::Boolean(true))?,
                ])
            })
            .unwrap()
        };
        let native = NativeLibrary::new(
            "boundary test",
            vec![1],
            [("invoke".into(), function)].into(),
        )
        .unwrap();
        let mut caller = Engine::new(EngineConfig {
            native_libraries: vec![native],
            ..Default::default()
        });
        let result = caller.evaluate_named("caller.ss", "(import (boundary test)) (invoke)");
        if operation == "caught-evaluate" {
            assert_eq!(result.unwrap().values, ["#t"]);
            assert!(rejected.load(Ordering::Acquire));
        } else {
            let error = result.unwrap_err();
            assert_eq!(error.kind, ErrorKind::Host);
            assert_eq!(
                error.cause.unwrap().downcast_ref::<Error>().unwrap().kind,
                ErrorKind::State
            );
        }
        assert!(session.is_terminal().unwrap());
        assert_eq!(session.evaluate("after.ss", "n").unwrap().values, [initial]);
        assert_eq!(
            caller.evaluate_named("reuse.ss", "42").unwrap().values,
            ["42"]
        );
        session.evaluate("normal.ss", "(set! n 42)").unwrap();
        assert_eq!(
            session.evaluate("normal-read.ss", "n").unwrap().values,
            ["42"]
        );
        TARGET.with(|slot| *slot.borrow_mut() = None);
    }
}

#[test]
fn externally_cancelled_token_is_not_reset_by_preview_or_submission() {
    let token = Cancellation::default();
    let mut engine = Engine::default();
    let session = engine.interaction_with_cancellation(token.clone()).unwrap();
    session.evaluate("a", "(define n 42)").unwrap();
    token.cancel();
    assert_eq!(
        session.inspect_input("b", "n").unwrap_err().kind,
        ErrorKind::Cancelled
    );
    assert!(token.is_cancelled());
    assert_eq!(
        session.start("b", "n").unwrap_err().kind,
        ErrorKind::Cancelled
    );
    assert!(token.is_cancelled());
    token.shared_flag().store(false, Ordering::Release);
    assert_eq!(session.evaluate("c", "n").unwrap().values, ["42"]);
}

struct Entered(Mutex<Option<mpsc::Sender<()>>>);
impl HostIo for Entered {
    fn read(&self, _: &mut [u8]) -> HostIoResult<usize> {
        Ok(0)
    }
    fn write(&self, _: HostStream, _: &[u8]) -> HostIoResult<()> {
        if let Some(entered) = self.0.lock().unwrap().take() {
            entered.send(()).unwrap();
        }
        Ok(())
    }
    fn flush(&self, _: HostStream) -> HostIoResult<()> {
        Ok(())
    }
}

#[test]
fn external_cancellation_stops_compile_time_transformer_and_session_recovers() {
    let token = Cancellation::default();
    let owner_token = token.clone();
    let (entered_tx, entered_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    let owner = std::thread::spawn(move || {
        let mut engine = Engine::new(EngineConfig {
            host_io: Some(Arc::new(Entered(Mutex::new(Some(entered_tx))))),
            ..Default::default()
        });
        let session = engine
            .interaction_with_cancellation(owner_token.clone())
            .unwrap();
        let error = session.start("macro", "(import (rnrs)) (define-syntax m (lambda (x) (display \"entered\") (let loop () (loop)))) (m)").unwrap_err();
        assert_eq!(error.kind, ErrorKind::Cancelled);
        assert!(owner_token.is_cancelled());
        owner_token.shared_flag().store(false, Ordering::Release);
        assert_eq!(session.evaluate("next", "42").unwrap().values, ["42"]);
        done_tx.send(()).unwrap();
    });
    let entered = entered_rx.recv_timeout(Duration::from_secs(5));
    token.cancel();
    assert!(entered.is_ok(), "transformer did not start");
    done_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("cancelled owner did not recover");
    owner.join().unwrap();
}

#[test]
fn default_session_clears_its_own_cancellation_between_inputs() {
    let mut engine = Engine::default();
    let session = engine.interaction().unwrap();
    session.cancel().unwrap();
    assert_eq!(
        session.inspect_input("x", "42").unwrap(),
        InputStatus::Complete
    );
    assert_eq!(session.evaluate("x", "42").unwrap().values, ["42"]);
}
