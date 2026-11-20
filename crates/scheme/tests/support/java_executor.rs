use parrot_scheme_rust::{
    AwaitError, Datum, EngineConfig, Error, ErrorKind, Execution, ExecutionScope, FiberState,
    HostIo, HostIoResult, HostOutcome, HostStream, NativeFunction, NativeLibrary, PendingState,
    PendingToken, SchemeExecutor,
};
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Barrier, Mutex,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::Duration,
};
const WAIT: Duration = Duration::from_secs(10);
const IMPORT: &str = "(import (rnrs) (parrot wait)) ";
fn integer(value: i64) -> Datum {
    Datum::Number(parrot_scheme_rust::Number::integer(value))
}
#[derive(Default)]
struct Counts {
    cancels: AtomicUsize,
    closes: AtomicUsize,
    calling: Mutex<Option<std::thread::ThreadId>>,
    closing: Mutex<Option<std::thread::ThreadId>>,
}
struct Fixture {
    config: EngineConfig,
    tokens: mpsc::Receiver<PendingToken>,
    counts: Arc<Counts>,
}
impl Fixture {
    fn new(timeout: Duration) -> Self {
        let (sender, tokens) = mpsc::channel();
        let counts = Arc::<Counts>::default();
        let observed = counts.clone();
        let function = NativeFunction::asynchronous(0, 0, move |c, _| {
            *observed.calling.lock().unwrap() = Some(std::thread::current().id());
            let (cancel, close) = (observed.clone(), observed.clone());
            let token = c.pending(
                timeout,
                move || {
                    cancel.cancels.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                },
                move || {
                    *close.closing.lock().unwrap() = Some(std::thread::current().id());
                    close.closes.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                },
            )?;
            sender.send(token.clone()).unwrap();
            Ok(HostOutcome::Pending(token))
        })
        .unwrap();
        Self {
            config: config(function),
            tokens,
            counts,
        }
    }
    fn executor(&self, capacity: usize, parallelism: usize) -> SchemeExecutor {
        SchemeExecutor::new(self.config.clone(), capacity, parallelism, 128).unwrap()
    }
    fn token(&self) -> PendingToken {
        self.tokens.recv_timeout(WAIT).unwrap()
    }
    fn counts(&self, cancels: usize, closes: usize) {
        assert_eq!(self.counts.cancels.load(Ordering::SeqCst), cancels);
        assert_eq!(self.counts.closes.load(Ordering::SeqCst), closes);
    }
}
fn config(function: NativeFunction) -> EngineConfig {
    EngineConfig {
        native_libraries: vec![
            NativeLibrary::new(
                "parrot wait",
                vec![1],
                BTreeMap::from([("await".into(), function)]),
            )
            .unwrap(),
        ],
        ..Default::default()
    }
}
fn value(execution: &Execution) -> Vec<String> {
    execution.wait(WAIT).unwrap().values
}
fn failure(execution: &Execution) -> Error {
    match execution.wait(WAIT).unwrap_err() {
        AwaitError::Failure(error) => error,
        other => panic!("expected language/host failure, got {other}"),
    }
}
fn stop(executor: &SchemeExecutor) {
    executor.close();
    assert!(executor.await_termination(WAIT).unwrap());
}
fn scoped(
    executor: &SchemeExecutor,
    source: &str,
    enroll: impl FnOnce(&parrot_scheme_rust::Fiber) -> parrot_scheme_rust::Result<ExecutionScope>
    + Send
    + 'static,
) -> Execution {
    executor
        .submit_with(
            source,
            1_000_000,
            vec!["scope.ss".into()],
            Some(Box::new(enroll)),
        )
        .unwrap()
}
struct Sink(Arc<dyn Fn() + Send + Sync>);
impl HostIo for Sink {
    fn read(&self, _: &mut [u8]) -> HostIoResult<usize> {
        Ok(0)
    }
    fn write(&self, _: HostStream, _: &[u8]) -> HostIoResult<()> {
        (self.0)();
        Ok(())
    }
    fn flush(&self, _: HostStream) -> HostIoResult<()> {
        Ok(())
    }
}
#[test]
fn concurrent_submissions_one_owner_independent_globals() {
    let f = Fixture::new(WAIT);
    let executor = f.executor(8, 4);
    let first = executor
        .submit(&format!("{IMPORT}(define x 40) (+ x (await))"))
        .unwrap();
    let second = executor
        .submit(&format!("{IMPORT}(define x 90) (+ x (await))"))
        .unwrap();
    let (a, b) = (f.token(), f.token());
    assert!(a.same_engine(&b));
    assert!(!a.same_fiber(&b));
    assert_ne!(
        *f.counts.calling.lock().unwrap(),
        Some(std::thread::current().id())
    );
    assert!(b.succeed(vec![integer(2)]).unwrap());
    assert_eq!(value(&second), ["92"]);
    assert!(!first.is_finished());
    assert!(a.succeed(vec![integer(2)]).unwrap());
    assert_eq!(value(&first), ["42"]);
    assert_eq!(
        *f.counts.calling.lock().unwrap(),
        *f.counts.closing.lock().unwrap()
    );
    f.counts(0, 2);
    stop(&executor);
}
#[test]
fn admission_counts_waiting_and_queued() {
    let f = Fixture::new(WAIT);
    let executor = f.executor(2, 1);
    let first = executor.submit(&format!("{IMPORT}(await)")).unwrap();
    let token = f.token();
    let second = executor.submit("(+ 20 22)").unwrap();
    assert_eq!(executor.submit("0").err().unwrap().kind, ErrorKind::State);
    assert!(token.succeed(vec![integer(1)]).unwrap());
    assert_eq!(value(&first), ["1"]);
    assert_eq!(value(&second), ["42"]);
    f.counts(0, 1);
    assert_eq!(value(&executor.submit("(+ 1 2)").unwrap()), ["3"]);
    stop(&executor);
}
#[test]
fn queued_cancellation_skips_compilation() {
    let f = Fixture::new(WAIT);
    let executor = f.executor(2, 1);
    let active = executor.submit(&format!("{IMPORT}(await)")).unwrap();
    let token = f.token();
    let queued = executor.submit("(").unwrap();
    assert!(queued.cancel());
    assert!(!queued.cancel());
    assert!(matches!(queued.wait(WAIT), Err(AwaitError::Cancelled)));
    assert!(!active.is_finished());
    f.counts(0, 0);
    assert!(token.succeed(vec![Datum::Boolean(true)]).unwrap());
    assert_eq!(value(&active), ["#t"]);
    stop(&executor);
}
#[test]
fn suspended_cancellation_retires_before_publication() {
    let f = Fixture::new(WAIT);
    let executor = f.executor(2, 1);
    let execution = executor
        .submit(&format!("{IMPORT}(await) (await)"))
        .unwrap();
    let token = f.token();
    assert!(execution.cancel());
    assert_eq!(failure(&execution).kind, ErrorKind::Cancelled);
    f.counts(1, 1);
    assert!(f.tokens.try_recv().is_err());
    assert!(token.is_retired());
    assert!(!token.succeed(vec![]).unwrap());
    assert!(!execution.cancel());
    stop(&executor);
}
#[test]
fn timeout_wakes_owner_and_runs_handlers() {
    let f = Fixture::new(Duration::from_millis(30));
    let executor = f.executor(4, 2);
    let execution = executor
        .submit(&format!(
            "{IMPORT}(guard (e ((assertion-violation? e) 'expired)) (await))"
        ))
        .unwrap();
    let token = f.token();
    assert_eq!(value(&execution), ["expired"]);
    assert_eq!(token.state(), PendingState::TimedOut);
    f.counts(1, 1);
    stop(&executor);
}
#[test]
fn failures_do_not_poison_other_work() {
    let f = Fixture::new(WAIT);
    let executor = f.executor(4, 2);
    let invalid = executor.submit("(").unwrap();
    let failed = executor.submit("(car 1)").unwrap();
    assert_eq!(failure(&invalid).kind, ErrorKind::Reader);
    assert_eq!(failure(&failed).kind, ErrorKind::Type);
    assert_eq!(value(&executor.submit("(+ 40 2)").unwrap()), ["42"]);
    stop(&executor);
    assert!(executor.termination_failure().is_none());
}
#[test]
fn runnable_fiber_does_not_starve_waiting() {
    let f = Fixture::new(WAIT);
    let executor = f.executor(4, 2);
    let infinite = executor
        .submit_with(
            "(let loop () (loop))",
            i64::MAX as u64,
            vec!["loop.ss".into()],
            None,
        )
        .unwrap();
    let waiting = executor.submit(&format!("{IMPORT}(await)")).unwrap();
    assert!(f.token().succeed(vec![integer(42)]).unwrap());
    assert_eq!(value(&waiting), ["42"]);
    assert!(!infinite.is_finished());
    assert!(infinite.cancel());
    assert_eq!(failure(&infinite).kind, ErrorKind::Cancelled);
    stop(&executor);
}
#[test]
fn close_retires_active_and_queued_on_owner() {
    let f = Fixture::new(WAIT);
    let executor = f.executor(4, 2);
    let a = executor.submit(&format!("{IMPORT}(await)")).unwrap();
    f.token();
    let b = executor.submit(&format!("{IMPORT}(await)")).unwrap();
    f.token();
    let queued = executor.submit("(").unwrap();
    executor.close();
    assert!(executor.submit("1").is_err());
    assert!(executor.await_termination(WAIT).unwrap());
    assert_eq!(failure(&a).kind, ErrorKind::Cancelled);
    assert_eq!(failure(&b).kind, ErrorKind::Cancelled);
    assert!(matches!(queued.wait(WAIT), Err(AwaitError::Cancelled)));
    f.counts(2, 2);
    assert_eq!(
        *f.counts.calling.lock().unwrap(),
        *f.counts.closing.lock().unwrap()
    );
    assert!(executor.termination_failure().is_none());
    stop(&executor);
}
#[test]
fn completion_and_termination_wait_for_cleanup() {
    for shutdown in [false, true] {
        let (send_token, tokens) = mpsc::channel();
        let (entered, entered_rx) = mpsc::channel();
        let (release, release_rx) = mpsc::channel();
        let release_rx = Arc::new(Mutex::new(release_rx));
        let function = NativeFunction::asynchronous(0, 0, move |c, _| {
            let (entered, release_rx) = (entered.clone(), release_rx.clone());
            let token = c.pending(
                WAIT,
                || Ok(()),
                move || {
                    entered.send(()).unwrap();
                    release_rx.lock().unwrap().recv_timeout(WAIT).unwrap();
                    Ok(())
                },
            )?;
            send_token.send(token.clone()).unwrap();
            Ok(HostOutcome::Pending(token))
        })
        .unwrap();
        let executor = SchemeExecutor::new(config(function), 4, 2, 128).unwrap();
        let execution = executor.submit(&format!("{IMPORT}(await)")).unwrap();
        let token = tokens.recv_timeout(WAIT).unwrap();
        if shutdown {
            executor.close();
        } else {
            assert!(token.succeed(vec![Datum::Boolean(true)]).unwrap());
        }
        entered_rx.recv_timeout(WAIT).unwrap();
        assert!(!execution.is_finished());
        assert!(matches!(
            execution.wait(Duration::ZERO),
            Err(AwaitError::Timeout)
        ));
        if shutdown {
            assert!(!executor.await_termination(Duration::ZERO).unwrap());
        }
        release.send(()).unwrap();
        if shutdown {
            assert!(executor.await_termination(WAIT).unwrap());
            assert!(execution.is_finished());
        } else {
            assert_eq!(value(&execution), ["#t"]);
        }
        stop(&executor);
    }
}
#[test]
fn command_line_multivalues_exit_and_early_wakeup() {
    let f = Fixture::new(WAIT);
    let executor = f.executor(4, 2);
    let mut args = vec!["argv.ss".into(), "original".into()];
    let argv = executor
        .submit_with(
            "(import (rnrs)) (command-line)",
            100_000,
            args.clone(),
            None,
        )
        .unwrap();
    args[1] = "changed".into();
    assert_eq!(value(&argv), ["(\"argv.ss\" \"original\")"]);
    assert_eq!(
        executor
            .submit("(values 2 3)")
            .unwrap()
            .wait(WAIT)
            .unwrap()
            .objects
            .len(),
        2
    );
    assert_eq!(
        executor
            .submit("(import (rnrs)) (exit 7)")
            .unwrap()
            .wait(WAIT)
            .unwrap()
            .exit_status,
        Some(7)
    );
    stop(&executor);
    let closes = Arc::new(AtomicUsize::new(0));
    let observed = closes.clone();
    let function = NativeFunction::asynchronous(0, 0, move |c, _| {
        let observed = observed.clone();
        let token = c.pending(
            WAIT,
            || Ok(()),
            move || {
                observed.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
        )?;
        assert!(token.succeed(vec![integer(42)])?);
        Ok(HostOutcome::Pending(token))
    })
    .unwrap();
    let executor = SchemeExecutor::new(config(function), 4, 2, 128).unwrap();
    for _ in 0..40 {
        assert_eq!(
            value(&executor.submit(&format!("{IMPORT}(await)")).unwrap()),
            ["42"]
        );
    }
    assert_eq!(closes.load(Ordering::SeqCst), 40);
    stop(&executor);
}
#[test]
fn simultaneous_submitters_respect_capacity() {
    let f = Fixture::new(WAIT);
    let executor = Arc::new(f.executor(4, 4));
    let start = Arc::new(Barrier::new(9));
    let workers: Vec<_> = (0..8)
        .map(|_| {
            let (executor, start) = (executor.clone(), start.clone());
            std::thread::spawn(move || {
                start.wait();
                executor.submit(&format!("{IMPORT}(await)")).ok()
            })
        })
        .collect();
    start.wait();
    let accepted: Vec<_> = workers
        .into_iter()
        .filter_map(|worker| worker.join().unwrap())
        .collect();
    assert_eq!(accepted.len(), 4);
    for _ in 0..4 {
        assert!(f.token().succeed(vec![Datum::Boolean(true)]).unwrap());
    }
    for execution in accepted {
        assert_eq!(value(&execution), ["#t"]);
    }
    f.counts(0, 4);
    stop(&executor);
}
#[test]
fn configuration_and_idle_close_bounds() {
    for (capacity, parallelism, slice) in [(0, 1, 128), (1, 2, 128), (1, 1, 0)] {
        assert_eq!(
            SchemeExecutor::new(EngineConfig::default(), capacity, parallelism, slice)
                .err()
                .unwrap()
                .kind,
            ErrorKind::Range
        );
    }
    let f = Fixture::new(WAIT);
    let executor = f.executor(1, 1);
    assert_eq!(
        executor
            .submit_with("1", 0, vec!["a".into()], None)
            .err()
            .unwrap()
            .kind,
        ErrorKind::Range
    );
    assert!(!executor.await_termination(Duration::ZERO).unwrap());
    stop(&executor);
    stop(&executor);
}
#[test]
fn executor_cancellation_completion_races() {
    let f = Fixture::new(WAIT);
    let executor = f.executor(2, 1);
    for iteration in 0..30 {
        let execution = executor.submit(&format!("{IMPORT}(await)")).unwrap();
        let token = f.token();
        let barrier = Arc::new(Barrier::new(3));
        let (cancel, go) = (execution.clone(), barrier.clone());
        let cancelling = std::thread::spawn(move || {
            go.wait();
            cancel.cancel()
        });
        let (callback, go) = (token.clone(), barrier.clone());
        let completing = std::thread::spawn(move || {
            go.wait();
            callback.succeed(vec![integer(42)]).unwrap()
        });
        barrier.wait();
        cancelling.join().unwrap();
        completing.join().unwrap();
        match execution.wait(WAIT) {
            Ok(result) => assert_eq!(result.values, ["42"]),
            Err(AwaitError::Failure(error)) => assert_eq!(error.kind, ErrorKind::Cancelled),
            other => panic!("{other:?}"),
        }
        assert!(execution.is_finished());
        assert!(token.is_retired());
        assert_eq!(f.counts.closes.load(Ordering::SeqCst), iteration + 1);
    }
    stop(&executor);
}
#[test]
fn scope_order_and_owner_identity() {
    let stage = Arc::new(AtomicUsize::new(0));
    let owner = Arc::new(Mutex::new(None));
    let (observed, observed_owner) = (stage.clone(), owner.clone());
    let config = EngineConfig {
        host_io: Some(Arc::new(Sink(Arc::new(move || {
            assert_eq!(observed.load(Ordering::SeqCst), 1);
            assert_eq!(
                *observed_owner.lock().unwrap(),
                Some(std::thread::current().id())
            );
        })))),
        ..Default::default()
    };
    let executor = SchemeExecutor::new(config, 4, 2, 128).unwrap();
    let caller = std::thread::current().id();
    let (enrolled, enrolled_owner) = (stage.clone(), owner.clone());
    let execution = scoped(&executor, "(display 1) 42", move |fiber| {
        assert_eq!(fiber.state(), FiberState::Ready);
        assert_ne!(caller, std::thread::current().id());
        *enrolled_owner.lock().unwrap() = Some(std::thread::current().id());
        assert_eq!(enrolled.fetch_add(1, Ordering::SeqCst), 0);
        Ok(Box::new(move |fiber| {
            assert_eq!(
                *enrolled_owner.lock().unwrap(),
                Some(std::thread::current().id())
            );
            assert!(fiber.is_terminal());
            assert_eq!(enrolled.fetch_add(1, Ordering::SeqCst), 1);
            Ok(())
        }))
    });
    assert_eq!(value(&execution), ["42"]);
    assert_eq!(stage.load(Ordering::SeqCst), 2);
    assert_ne!(*owner.lock().unwrap(), Some(caller));
    stop(&executor);
}
#[test]
fn compile_failure_does_not_enroll_runtime_failure_retires() {
    let opens = Arc::new(AtomicUsize::new(0));
    let closes = Arc::new(AtomicUsize::new(0));
    let f = Fixture::new(WAIT);
    let executor = f.executor(4, 2);
    for source in ["(", "(car 1)"] {
        let (opens, closes) = (opens.clone(), closes.clone());
        let execution = scoped(&executor, source, move |_| {
            opens.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(move |fiber| {
                assert!(fiber.is_terminal());
                closes.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }))
        });
        assert!(matches!(execution.wait(WAIT), Err(AwaitError::Failure(_))));
    }
    assert_eq!(opens.load(Ordering::SeqCst), 1);
    assert_eq!(closes.load(Ordering::SeqCst), 1);
    stop(&executor);
}
#[test]
fn setup_failure_releases_capacity() {
    let f = Fixture::new(WAIT);
    let executor = f.executor(4, 2);
    let denied = Error::host(std::io::Error::other("enrollment failed"));
    for _ in 0..8 {
        let saved = denied.clone();
        let execution = scoped(&executor, "(error 'unreachable)", move |_| Err(saved));
        let error = failure(&execution);
        assert!(Arc::ptr_eq(
            error.cause.as_ref().unwrap(),
            denied.cause.as_ref().unwrap()
        ));
        assert!(
            error
                .cause
                .unwrap()
                .downcast_ref::<std::io::Error>()
                .is_some()
        );
    }
    assert_eq!(value(&executor.submit("42").unwrap()), ["42"]);
    stop(&executor);
    assert!(executor.termination_failure().is_none());
}
#[test]
fn queued_cancellation_does_not_enroll() {
    let opens = Arc::new(AtomicUsize::new(0));
    let f = Fixture::new(WAIT);
    let executor = f.executor(4, 2);
    let a = executor.submit(&format!("{IMPORT}(await)")).unwrap();
    f.token();
    let b = executor.submit(&format!("{IMPORT}(await)")).unwrap();
    f.token();
    let observed = opens.clone();
    let queued = scoped(&executor, "(", move |_| {
        observed.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(|_| Ok(())))
    });
    queued.cancel();
    assert!(matches!(queued.wait(WAIT), Err(AwaitError::Cancelled)));
    assert_eq!(opens.load(Ordering::SeqCst), 0);
    a.cancel();
    b.cancel();
    stop(&executor);
}
#[test]
fn scope_retirement_precedes_completion_without_admission_lock() {
    let (entered, entered_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let executor = SchemeExecutor::new(EngineConfig::default(), 1, 1, 128).unwrap();
    let execution = scoped(&executor, "42", move |_| {
        Ok(Box::new(move |_| {
            entered.send(()).unwrap();
            release_rx.recv_timeout(WAIT).unwrap();
            Ok(())
        }))
    });
    entered_rx.recv_timeout(WAIT).unwrap();
    assert!(!execution.is_finished());
    assert!(executor.submit("1").is_err());
    release.send(()).unwrap();
    assert_eq!(value(&execution), ["42"]);
    stop(&executor);
}
#[test]
fn pending_resources_retire_before_scope() {
    let f = Fixture::new(WAIT);
    let closes = Arc::new(AtomicUsize::new(0));
    let (observed, resources) = (closes.clone(), f.counts.clone());
    let executor = f.executor(4, 2);
    let execution = scoped(&executor, &format!("{IMPORT}(await) (await)"), move |_| {
        Ok(Box::new(move |fiber| {
            assert!(fiber.is_terminal());
            assert_eq!(resources.closes.load(Ordering::SeqCst), 1);
            observed.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }))
    });
    let pending = f.token();
    execution.cancel();
    assert_eq!(failure(&execution).kind, ErrorKind::Cancelled);
    assert_eq!(closes.load(Ordering::SeqCst), 1);
    assert!(!pending.succeed(vec![]).unwrap());
    assert!(f.tokens.try_recv().is_err());
    stop(&executor);
}
#[test]
fn ordinary_scope_failure_keeps_executor_usable() {
    let f = Fixture::new(WAIT);
    let executor = f.executor(4, 2);
    let execution = scoped(&executor, "42", |_| {
        Ok(Box::new(|_| {
            Err(Error::host(std::io::Error::other("scope cleanup failed")))
        }))
    });
    assert!(
        failure(&execution)
            .cause
            .unwrap()
            .downcast_ref::<std::io::Error>()
            .is_some()
    );
    assert_eq!(value(&executor.submit("42").unwrap()), ["42"]);
    stop(&executor);
    assert!(executor.termination_failure().is_none());
}
#[test]
fn shutdown_during_setup_skips_user_effects() {
    let effects = Arc::new(AtomicUsize::new(0));
    let observed = effects.clone();
    let closes = Arc::new(AtomicUsize::new(0));
    let retired = closes.clone();
    let config = EngineConfig {
        host_io: Some(Arc::new(Sink(Arc::new(move || {
            observed.fetch_add(1, Ordering::SeqCst);
        })))),
        ..Default::default()
    };
    let executor = SchemeExecutor::new(config, 4, 2, 128).unwrap();
    let (entered, entered_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let execution = scoped(&executor, "(display 1)", move |_| {
        entered.send(()).unwrap();
        release_rx.recv_timeout(WAIT).unwrap();
        Ok(Box::new(move |fiber| {
            assert!(fiber.is_terminal());
            retired.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }))
    });
    entered_rx.recv_timeout(WAIT).unwrap();
    executor.close();
    release.send(()).unwrap();
    assert!(executor.await_termination(WAIT).unwrap());
    assert_eq!(failure(&execution).kind, ErrorKind::Cancelled);
    assert_eq!(effects.load(Ordering::SeqCst), 0);
    assert_eq!(closes.load(Ordering::SeqCst), 1);
    stop(&executor);
}
#[test]
fn fatal_scope_failure_stops_admission_and_retires_others() {
    for failing_source in ["42", "(car 1)"] {
        let f = Fixture::new(WAIT);
        let executor = f.executor(4, 2);
        let closes = Arc::new(AtomicUsize::new(0));
        let observed = closes.clone();
        let waiting = scoped(&executor, &format!("{IMPORT}(await)"), move |_| {
            Ok(Box::new(move |_| {
                observed.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }))
        });
        let pending = f.token();
        let fatal = Arc::new("fatal scope cleanup".to_string());
        let saved = fatal.clone();
        let failed = scoped(&executor, failing_source, move |_| {
            Ok(Box::new(move |_| std::panic::panic_any(saved)))
        });
        let error = failure(&failed);
        assert_eq!(error.kind, ErrorKind::Fatal);
        error
            .cause
            .as_ref()
            .unwrap()
            .downcast_ref::<parrot_scheme_rust::FatalPanic>()
            .unwrap()
            .with_payload::<Arc<String>, _>(|payload| {
                assert!(Arc::ptr_eq(payload.unwrap(), &fatal))
            });
        if failing_source != "42" {
            assert!(
                error
                    .suppressed
                    .iter()
                    .any(|failure| failure.kind == ErrorKind::Type)
            );
        }
        assert!(executor.await_termination(WAIT).unwrap());
        assert_eq!(
            executor.termination_failure().unwrap().kind,
            ErrorKind::Fatal
        );
        assert_eq!(failure(&waiting).kind, ErrorKind::Cancelled);
        assert!(executor.submit("1").is_err());
        f.counts(1, 1);
        assert_eq!(closes.load(Ordering::SeqCst), 1);
        assert!(!pending.succeed(vec![]).unwrap());
        stop(&executor);
    }
}
#[test]
fn owner_callbacks_cannot_wait_on_own_executor() {
    let reference: Arc<Mutex<Option<std::sync::Weak<SchemeExecutor>>>> = Arc::default();
    let observed = reference.clone();
    let checked = Arc::new(AtomicUsize::new(0));
    let calls = checked.clone();
    let config = EngineConfig {
        host_io: Some(Arc::new(Sink(Arc::new(move || {
            let executor = observed
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .upgrade()
                .unwrap();
            assert_eq!(
                executor.await_termination(Duration::ZERO).unwrap_err().kind,
                ErrorKind::State
            );
            let child = executor.submit("42").unwrap();
            assert!(matches!(
                child.wait(Duration::ZERO),
                Err(AwaitError::State(_))
            ));
            calls.fetch_add(1, Ordering::SeqCst);
        })))),
        ..Default::default()
    };
    let executor = Arc::new(SchemeExecutor::new(config, 4, 2, 128).unwrap());
    *reference.lock().unwrap() = Some(Arc::downgrade(&executor));
    assert!(value(&executor.submit("(display 1)").unwrap()).is_empty());
    assert_eq!(checked.load(Ordering::SeqCst), 1);
    stop(&executor);
}
#[test]
fn fatal_native_body_retires_waiters() {
    let f = Fixture::new(WAIT);
    let mut cfg = f.config.clone();
    let fatal = Arc::new("fatal host".to_string());
    let saved = fatal.clone();
    cfg.native_libraries.push(
        NativeLibrary::new(
            "parrot fatal",
            vec![1],
            BTreeMap::from([(
                "fail".into(),
                NativeFunction::new(0, 0, move |_, _| std::panic::panic_any(saved.clone()))
                    .unwrap(),
            )]),
        )
        .unwrap(),
    );
    let executor = SchemeExecutor::new(cfg, 4, 2, 128).unwrap();
    let waiting = executor.submit(&format!("{IMPORT}(await)")).unwrap();
    let pending = f.token();
    let failed = executor
        .submit("(import (rnrs) (parrot fatal)) (fail)")
        .unwrap();
    let error = failure(&failed);
    assert_eq!(error.kind, ErrorKind::Fatal);
    error
        .cause
        .as_ref()
        .unwrap()
        .downcast_ref::<parrot_scheme_rust::FatalPanic>()
        .unwrap()
        .with_payload::<Arc<String>, _>(|payload| assert!(Arc::ptr_eq(payload.unwrap(), &fatal)));
    assert!(executor.await_termination(WAIT).unwrap());
    assert_eq!(
        executor.termination_failure().unwrap().kind,
        ErrorKind::Fatal
    );
    assert!(waiting.is_finished());
    assert!(pending.is_retired());
    f.counts(1, 1);
    assert!(executor.submit("0").is_err());
    stop(&executor);
}

#[test]
fn ordinary_pending_cleanup_failure_keeps_executor_usable() {
    let (send, receive) = mpsc::channel();
    let function = NativeFunction::asynchronous(0, 0, move |c, _| {
        let token = c.pending(
            WAIT,
            || Ok(()),
            || Err(Error::host(std::io::Error::other("cleanup failed"))),
        )?;
        send.send(token.clone()).unwrap();
        Ok(HostOutcome::Pending(token))
    })
    .unwrap();
    let executor = SchemeExecutor::new(config(function), 4, 2, 128).unwrap();
    let execution = executor.submit(&format!("{IMPORT}(await)")).unwrap();
    assert!(
        receive
            .recv_timeout(WAIT)
            .unwrap()
            .succeed(vec![Datum::Boolean(true)])
            .unwrap()
    );
    let error = failure(&execution);
    assert_eq!(error.kind, ErrorKind::Host);
    assert_eq!(error.suppressed.len(), 1);
    assert!(
        error.suppressed[0]
            .cause
            .as_ref()
            .unwrap()
            .downcast_ref::<std::io::Error>()
            .is_some()
    );
    assert_eq!(value(&executor.submit("42").unwrap()), ["42"]);
    stop(&executor);
    assert!(executor.termination_failure().is_none());
}

#[test]
fn fatal_pending_cleanup_retires_other_fibers() {
    let (send, receive) = mpsc::channel();
    let calls = Arc::new(AtomicUsize::new(0));
    let closes = Arc::new(AtomicUsize::new(0));
    let cancels = Arc::new(AtomicUsize::new(0));
    let (seen_closes, seen_cancels) = (closes.clone(), cancels.clone());
    let fatal = Arc::new("fatal pending close".to_string());
    let payload = fatal.clone();
    let function = NativeFunction::asynchronous(0, 0, move |c, _| {
        let index = calls.fetch_add(1, Ordering::SeqCst);
        let (closes, cancels, payload) =
            (seen_closes.clone(), seen_cancels.clone(), payload.clone());
        let token = c.pending(
            WAIT,
            move || {
                cancels.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
            move || {
                closes.fetch_add(1, Ordering::SeqCst);
                if index == 0 {
                    std::panic::panic_any(payload);
                }
                Ok(())
            },
        )?;
        send.send(token.clone()).unwrap();
        Ok(HostOutcome::Pending(token))
    })
    .unwrap();
    let executor = SchemeExecutor::new(config(function), 4, 2, 128).unwrap();
    let first = executor.submit(&format!("{IMPORT}(await)")).unwrap();
    let a = receive.recv_timeout(WAIT).unwrap();
    let second = executor.submit(&format!("{IMPORT}(await)")).unwrap();
    let b = receive.recv_timeout(WAIT).unwrap();
    assert!(a.succeed(vec![Datum::Boolean(true)]).unwrap());
    assert!(executor.await_termination(WAIT).unwrap());
    executor
        .termination_failure()
        .unwrap()
        .cause
        .as_ref()
        .unwrap()
        .downcast_ref::<parrot_scheme_rust::FatalPanic>()
        .unwrap()
        .with_payload::<Arc<String>, _>(|p| assert!(Arc::ptr_eq(p.unwrap(), &fatal)));
    assert!(a.is_retired() && b.is_retired());
    assert!(first.is_finished() && second.is_finished());
    assert_eq!(failure(&first).kind, ErrorKind::Fatal);
    assert_eq!(failure(&second).kind, ErrorKind::Cancelled);
    assert_eq!(closes.load(Ordering::SeqCst), 2);
    assert_eq!(cancels.load(Ordering::SeqCst), 1);
    assert!(executor.submit("1").is_err());
    stop(&executor);
}

#[test]
fn fatal_shutdown_scope_completes_every_execution() {
    let f = Fixture::new(WAIT);
    let executor = f.executor(4, 2);
    let closes = Arc::new(AtomicUsize::new(0));
    let fatal = Arc::new("fatal shutdown scope".to_string());
    let payload = fatal.clone();
    let a = scoped(&executor, &format!("{IMPORT}(await)"), move |_| {
        Ok(Box::new(move |_| std::panic::panic_any(payload)))
    });
    let ta = f.token();
    let observed = closes.clone();
    let b = scoped(&executor, &format!("{IMPORT}(await)"), move |_| {
        Ok(Box::new(move |fiber| {
            assert!(fiber.is_terminal());
            observed.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }))
    });
    let tb = f.token();
    let queued = executor.submit("(").unwrap();
    executor.close();
    assert!(executor.await_termination(WAIT).unwrap());
    executor
        .termination_failure()
        .unwrap()
        .cause
        .as_ref()
        .unwrap()
        .downcast_ref::<parrot_scheme_rust::FatalPanic>()
        .unwrap()
        .with_payload::<Arc<String>, _>(|p| assert!(Arc::ptr_eq(p.unwrap(), &fatal)));
    assert_eq!(closes.load(Ordering::SeqCst), 1);
    f.counts(2, 2);
    assert_eq!(failure(&a).kind, ErrorKind::Fatal);
    assert_eq!(failure(&b).kind, ErrorKind::Cancelled);
    assert_eq!(failure(&queued).kind, ErrorKind::Fatal);
    assert!(a.is_finished() && b.is_finished() && queued.is_finished());
    assert!(ta.is_retired() && tb.is_retired());
    stop(&executor);
}

#[test]
fn cancelled_compilation_never_enrolls_and_executor_recovers() {
    let (entered, entered_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let release_rx = Mutex::new(release_rx);
    let opens = Arc::new(AtomicUsize::new(0));
    let seen = opens.clone();
    let cfg = EngineConfig {
        host_io: Some(Arc::new(Sink(Arc::new(move || {
            entered.send(()).unwrap();
            release_rx.lock().unwrap().recv_timeout(WAIT).unwrap();
        })))),
        ..Default::default()
    };
    let executor = SchemeExecutor::new(cfg, 4, 2, 128).unwrap();
    let execution = scoped(
        &executor,
        "(import (rnrs)) (define-syntax m (lambda (s) (display \"compiling\") (let loop () (loop)))) (m)",
        move |_| {
            seen.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(|_| Ok(())))
        },
    );
    entered_rx.recv_timeout(WAIT).unwrap();
    assert!(execution.cancel());
    release.send(()).unwrap();
    assert_eq!(failure(&execution).kind, ErrorKind::Cancelled);
    assert_eq!(opens.load(Ordering::SeqCst), 0);
    assert_eq!(value(&executor.submit("42").unwrap()), ["42"]);
    stop(&executor);
    assert!(executor.termination_failure().is_none());
}
