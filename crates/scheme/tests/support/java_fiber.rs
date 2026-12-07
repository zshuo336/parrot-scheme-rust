use parrot_scheme_rust::{
    Cancellation, Clock, Datum, Engine, EngineConfig, Error, ErrorKind, Evaluation, HostOutcome,
    Limits, NativeContext, NativeFunction, NativeLibrary, PendingState, PendingToken, Result, Root,
    RunState, Vm,
};
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Barrier, Mutex,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    time::Duration,
};
const IMPORT: &str = "(import (rnrs) (parrot async)) ";
struct Callback<T> {
    thread: std::thread::JoinHandle<()>,
    result: std::sync::mpsc::Receiver<T>,
}
impl<T> Callback<T> {
    fn join(self) -> std::thread::Result<T> {
        let result = self
            .result
            .recv_timeout(Duration::from_secs(5))
            .expect("callback did not finish within the original five-second deadline");
        self.thread.join().map(|()| result)
    }
}
fn spawn_callback<T: Send + 'static>(action: impl FnOnce() -> T + Send + 'static) -> Callback<T> {
    let (sender, result) = std::sync::mpsc::sync_channel(1);
    let thread = std::thread::spawn(move || {
        let _ = sender.send(action());
    });
    Callback { thread, result }
}
#[path = "java_engine.rs"]
mod java_engine;
fn integer(value: i64) -> Datum {
    Datum::Number(parrot_scheme_rust::Number::integer(value))
}
#[derive(Default)]
struct TestClock(AtomicU64);
impl Clock for TestClock {
    fn now(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}
struct Fixture {
    clock: Arc<TestClock>,
    tokens: Arc<Mutex<Vec<PendingToken>>>,
    cancels: Arc<AtomicUsize>,
    closes: Arc<AtomicUsize>,
}
impl Fixture {
    fn new() -> Self {
        Self {
            clock: Arc::new(TestClock(AtomicU64::new(100))),
            tokens: Arc::default(),
            cancels: Arc::default(),
            closes: Arc::default(),
        }
    }
    fn vm_with(
        &self,
        body: impl Fn(&mut NativeContext<'_>, &[Root]) -> Result<HostOutcome> + Send + Sync + 'static,
    ) -> Vm {
        let mut vm = Vm::default();
        vm.set_clock(self.clock.clone()).unwrap();
        vm.add_native_library(
            NativeLibrary::new(
                "parrot async",
                vec![1],
                BTreeMap::from([(
                    "wait-value".into(),
                    NativeFunction::asynchronous(0, 0, body).unwrap(),
                )]),
            )
            .unwrap(),
        )
        .unwrap();
        vm
    }
    fn vm(&self) -> Vm {
        let (tokens, cancels, closes) = (
            self.tokens.clone(),
            self.cancels.clone(),
            self.closes.clone(),
        );
        self.vm_with(move |context, _| {
            let (cancels, closes) = (cancels.clone(), closes.clone());
            let token = context.pending(
                Duration::from_nanos(10),
                move || {
                    cancels.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                },
                move || {
                    closes.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                },
            )?;
            tokens.lock().unwrap().push(token.clone());
            Ok(HostOutcome::Pending(token))
        })
    }
    fn token(&self, n: usize) -> PendingToken {
        self.tokens.lock().unwrap()[n].clone()
    }
    fn counts(&self, cancels: usize, closes: usize) {
        assert_eq!(self.cancels.load(Ordering::SeqCst), cancels);
        assert_eq!(self.closes.load(Ordering::SeqCst), closes);
    }
}
fn start(vm: &mut Vm, source: &str) {
    vm.start(&format!("{IMPORT}{source}")).unwrap();
}
fn waiting(vm: &mut Vm) {
    for _ in 0..10_000 {
        match vm.run_slice(128).unwrap() {
            RunState::Waiting { .. } => return,
            RunState::Complete(result) => panic!("expected waiting, got {:?}", result.values),
            RunState::Yielded => {}
        }
    }
    panic!("execution did not suspend");
}
fn finish(vm: &mut Vm) -> Result<Evaluation> {
    for _ in 0..10_000 {
        match vm.run_slice(256)? {
            RunState::Complete(result) => return Ok(result),
            RunState::Waiting { .. } => assert_ne!(
                vm.pending_operation().unwrap().state(),
                PendingState::Pending
            ),
            RunState::Yielded => {}
        }
    }
    panic!("execution did not finish");
}
#[test]
fn bounded_slices_and_independent_globals() {
    let mut engine = Engine::default();
    let a = engine.start(
        "(define n 0) (let loop ((i 1000)) (if (= i 0) n (begin (set! n (+ n 1)) (loop (- i 1)))))",
    )
    .unwrap();
    let b = engine.start("(define n 90) (let loop ((i 1000)) (if (= i 0) n (begin (set! n (+ n 2)) (loop (- i 1)))))").unwrap();
    let mut turns = 0;
    while !a.is_terminal() || !b.is_terminal() {
        for fiber in [&a, &b] {
            if !fiber.is_terminal() {
                let before = fiber.statistics().instructions;
                fiber.run_slice(17).unwrap();
                assert!(fiber.statistics().instructions - before <= 17);
            }
        }
        turns += 1;
        assert!(turns < 10_000);
    }
    for (fiber, value) in [&a, &b].into_iter().zip(["1000", "2090"]) {
        let result = fiber.result().unwrap();
        assert_eq!(result.values, [value]);
        assert!(result.statistics.max_frames <= 2);
    }
    engine.close().unwrap();
}
#[test]
fn waiting_polls_do_not_charge_or_repeat() {
    let f = Fixture::new();
    let mut vm = f.vm();
    start(&mut vm, "(wait-value)");
    waiting(&mut vm);
    let before = vm.statistics().instructions;
    for _ in 0..1000 {
        assert!(matches!(vm.run_slice(1).unwrap(), RunState::Waiting { .. }));
    }
    assert_eq!(vm.statistics().instructions, before);
    assert_eq!(f.tokens.lock().unwrap().len(), 1);
    assert_eq!(f.token(0).remaining(), Duration::from_nanos(10));
    assert!(f.token(0).succeed(vec![integer(42)]).unwrap());
    assert_eq!(finish(&mut vm).unwrap().values, ["42"]);
    f.counts(0, 1);
}
#[test]
fn callback_threads_only_publish() {
    let f = Fixture::new();
    let closer = Arc::new(Mutex::new(None));
    let saved = closer.clone();
    let tokens = f.tokens.clone();
    let mut vm = f.vm_with(move |context, _| {
        let saved = saved.clone();
        let token = context.pending(
            Duration::from_nanos(10),
            || Ok(()),
            move || {
                *saved.lock().unwrap() = Some(std::thread::current().id());
                Ok(())
            },
        )?;
        tokens.lock().unwrap().push(token.clone());
        Ok(HostOutcome::Pending(token))
    });
    start(&mut vm, "(+ 1 (wait-value))");
    waiting(&mut vm);
    let before = vm.statistics().instructions;
    let token = f.token(0);
    assert!(
        spawn_callback(move || token.succeed(vec![integer(41)]).unwrap())
            .join()
            .unwrap()
    );
    assert!(vm.pending_operation().is_some());
    assert_eq!(vm.statistics().instructions, before);
    assert!(closer.lock().unwrap().is_none());
    assert_eq!(finish(&mut vm).unwrap().values, ["42"]);
    assert_eq!(*closer.lock().unwrap(), Some(std::thread::current().id()));
}
#[test]
fn repeated_immediate_completions_keep_one_shot_results_and_retirement() {
    let fixture = Fixture::new();
    let operations = Arc::new(AtomicUsize::new(0));
    let calls = operations.clone();
    let cancels = fixture.cancels.clone();
    let closes = fixture.closes.clone();
    let mut vm = fixture.vm_with(move |context, _| {
        let number = calls.fetch_add(1, Ordering::SeqCst) + 1;
        let cancels = cancels.clone();
        let closes = closes.clone();
        let token = context.pending(
            Duration::from_secs(2),
            move || {
                cancels.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
            move || {
                closes.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
        )?;
        assert!(token.succeed(vec![integer(number as i64)])?);
        assert!(!token.succeed(vec![integer(-1)])?);
        Ok(HostOutcome::Pending(token))
    });
    start(
        &mut vm,
        "(let loop ((n 1000) (sum 0)) (if (= n 0) sum (loop (- n 1) (+ sum (wait-value)))))",
    );
    assert_eq!(finish(&mut vm).unwrap().values, ["500500"]);
    assert_eq!(operations.load(Ordering::SeqCst), 1000);
    fixture.counts(0, 1000);
}

#[test]
fn immediate_completion_is_not_lost() {
    let f = Fixture::new();
    let closes = f.closes.clone();
    let cancels = f.cancels.clone();
    let mut vm = f.vm_with(move |context, _| {
        let (closes, cancels) = (closes.clone(), cancels.clone());
        let token = context.pending(
            Duration::from_nanos(10),
            move || {
                cancels.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
            move || {
                closes.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
        )?;
        assert!(token.succeed(vec![integer(42)])?);
        Ok(HostOutcome::Pending(token))
    });
    start(&mut vm, "(wait-value)");
    assert_eq!(finish(&mut vm).unwrap().values, ["42"]);
    f.counts(0, 1);
}
#[test]
fn done_and_host_errors() {
    let f = Fixture::new();
    let mut vm = f.vm_with(|c, _| Ok(HostOutcome::Done(vec![c.integer(2)?, c.integer(3)?])));
    start(&mut vm, "(call-with-values wait-value list)");
    assert_eq!(finish(&mut vm).unwrap().values, ["(2 3)"]);
    let mut vm = f.vm_with(|_, _| Err(Error::new(ErrorKind::Host, "expected")));
    start(
        &mut vm,
        "(guard (e ((assertion-violation? e) 'caught)) (wait-value))",
    );
    assert_eq!(finish(&mut vm).unwrap().values, ["caught"]);
    let mut vm = f.vm_with(|_, _| Err(Error::host(std::io::Error::other("private details"))));
    start(&mut vm, "(wait-value)");
    let error = finish(&mut vm).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Host);
    assert!(!error.message.contains("private details"));
    assert!(
        error
            .cause
            .unwrap()
            .downcast_ref::<std::io::Error>()
            .is_some()
    );
}
#[test]
fn resumed_failure_keeps_handlers_and_wind_order() {
    let f = Fixture::new();
    let mut vm = f.vm();
    start(
        &mut vm,
        "(define events '()) (define (add x) (set! events (append events (list x)))) (define result (guard (e ((assertion-violation? e) (add 'caught) 7)) (dynamic-wind (lambda () (add 'before)) (lambda () (wait-value)) (lambda () (add 'after))))) (list result events)",
    );
    waiting(&mut vm);
    assert!(f.token(0).fail(Error::new(ErrorKind::Host, "expected")));
    assert_eq!(
        finish(&mut vm).unwrap().values,
        ["(7 (before after caught))"]
    );
    f.counts(0, 1);
}
#[test]
fn continuation_does_not_clone_operation() {
    let f = Fixture::new();
    let mut vm = f.vm();
    start(
        &mut vm,
        "(let ((resume #f) (rounds 0)) (let ((value (call/cc (lambda (k) (set! resume k) (wait-value))))) (set! rounds (+ rounds 1)) (if (= rounds 1) (resume (+ value 1)) (list value rounds))))",
    );
    waiting(&mut vm);
    assert!(f.token(0).succeed(vec![integer(41)]).unwrap());
    assert_eq!(finish(&mut vm).unwrap().values, ["(42 2)"]);
    assert_eq!(f.tokens.lock().unwrap().len(), 1);
    f.counts(0, 1);
}
#[test]
fn repeated_and_late_completions() {
    let f = Fixture::new();
    let mut vm = f.vm();
    start(
        &mut vm,
        "(let* ((a (wait-value)) (b (wait-value))) (+ a b))",
    );
    waiting(&mut vm);
    let first = f.token(0);
    assert!(first.succeed(vec![integer(20)]).unwrap());
    waiting(&mut vm);
    let second = f.token(1);
    assert!(first.same_engine(&second));
    assert!(first.same_fiber(&second));
    assert!(first.same_generation(&second));
    assert!(second.operation_id() > first.operation_id());
    assert!(!first.succeed(vec![integer(999)]).unwrap());
    assert!(!first.fail(Error::new(ErrorKind::Host, "late")));
    assert_eq!(first.rejected_completions(), 2);
    assert!(vm.pending_operation().is_some());
    assert!(second.succeed(vec![integer(22)]).unwrap());
    assert_eq!(finish(&mut vm).unwrap().values, ["42"]);
    f.counts(0, 2);
}
#[test]
fn completion_bundle_is_owned() {
    let f = Fixture::new();
    let mut vm = f.vm();
    start(&mut vm, "(call-with-values wait-value list)");
    waiting(&mut vm);
    let mut values = vec![integer(42)];
    assert!(f.token(0).succeed(values.clone()).unwrap());
    values.clear();
    assert_eq!(finish(&mut vm).unwrap().values, ["(42)"]);
}
#[test]
fn invalid_results_leave_slot_and_zero_values() {
    let f = Fixture::new();
    let mut vm = f.vm();
    start(&mut vm, "(call-with-values wait-value list)");
    waiting(&mut vm);
    let token = f.token(0);
    assert_eq!(
        token
            .succeed(vec![Datum::Boolean(true); 4097])
            .unwrap_err()
            .kind,
        ErrorKind::Range
    );
    assert_eq!(token.state(), PendingState::Pending);
    assert!(token.succeed(vec![]).unwrap());
    assert_eq!(finish(&mut vm).unwrap().values, ["()"]);
}
#[test]
fn deadline_and_late_callback() {
    for late in [false, true] {
        let f = Fixture::new();
        let mut vm = f.vm();
        start(&mut vm, "(wait-value)");
        waiting(&mut vm);
        f.clock.0.store(110, Ordering::SeqCst);
        let token = f.token(0);
        if late {
            let callback = token.clone();
            assert!(
                !spawn_callback(move || callback.succeed(vec![Datum::Boolean(true)]).unwrap())
                    .join()
                    .unwrap()
            );
            assert_eq!(token.state(), PendingState::TimedOut);
            f.counts(0, 0);
        }
        assert_eq!(finish(&mut vm).unwrap_err().kind, ErrorKind::HostTimeout);
        assert_eq!(token.state(), PendingState::TimedOut);
        f.counts(1, 1);
        assert!(token.is_retired());
        assert!(!token.succeed(vec![Datum::Boolean(true)]).unwrap());
        vm.abort().unwrap();
        f.counts(1, 1);
    }
    let f = Fixture::new();
    let mut vm = f.vm();
    start(
        &mut vm,
        "(guard (e ((assertion-violation? e) 'timeout)) (wait-value))",
    );
    waiting(&mut vm);
    f.clock.0.store(110, Ordering::SeqCst);
    let token = f.token(0);
    let callback = token.clone();
    assert!(
        !spawn_callback(move || callback.succeed(vec![Datum::Boolean(true)]).unwrap())
            .join()
            .unwrap()
    );
    assert_eq!(token.state(), PendingState::TimedOut);
    f.counts(0, 0);
    assert_eq!(finish(&mut vm).unwrap().values, ["timeout"]);
    f.counts(1, 1);
}
#[test]
fn completion_before_deadline_wins() {
    let f = Fixture::new();
    let mut vm = f.vm();
    start(&mut vm, "(wait-value)");
    waiting(&mut vm);
    f.clock.0.store(109, Ordering::SeqCst);
    assert!(f.token(0).succeed(vec![integer(42)]).unwrap());
    f.clock.0.store(200, Ordering::SeqCst);
    assert_eq!(finish(&mut vm).unwrap().values, ["42"]);
    f.counts(0, 1);
}
#[test]
fn cancellation_discards_publication_and_prevents_submission() {
    for published in [false, true] {
        let f = Fixture::new();
        let mut engine = Engine::new(java_engine::configuration(&f));
        let source = if published {
            "(wait-value) (wait-value)"
        } else {
            "(guard (e (else 'caught)) (wait-value) (wait-value))"
        };
        let fiber = engine.start(&format!("{IMPORT}{source}")).unwrap();
        java_engine::fiber_waiting(&fiber);
        if published {
            assert!(f.token(0).succeed(vec![Datum::Boolean(true)]).unwrap());
        }
        let cancellation = fiber.cancellation();
        spawn_callback(move || cancellation.cancel())
            .join()
            .unwrap();
        assert_eq!(
            java_engine::fiber_finish(&fiber).unwrap_err().kind,
            ErrorKind::Cancelled
        );
        assert_eq!(fiber.state(), parrot_scheme_rust::FiberState::Cancelled);
        assert_eq!(f.tokens.lock().unwrap().len(), 1);
        f.counts(usize::from(!published), 1);
        assert!(!f.token(0).succeed(vec![]).unwrap());
        engine.close().unwrap();
    }
}
#[test]
fn duplicate_callbacks_race_once() {
    let f = Fixture::new();
    for _ in 0..32 {
        let mut vm = f.vm();
        start(&mut vm, "(wait-value)");
        waiting(&mut vm);
        let token = vm.pending_operation().unwrap();
        let barrier = Arc::new(Barrier::new(3));
        let workers: Vec<_> = (1..=2)
            .map(|n| {
                let token = token.clone();
                let barrier = barrier.clone();
                spawn_callback(move || {
                    barrier.wait();
                    token.succeed(vec![integer(n)]).unwrap()
                })
            })
            .collect();
        barrier.wait();
        let wins = workers
            .into_iter()
            .map(|worker| usize::from(worker.join().unwrap()))
            .sum::<usize>();
        assert_eq!(wins, 1);
        let values = finish(&mut vm).unwrap().values;
        assert!([vec!["1"], vec!["2"]].iter().any(|value| *value == values));
        assert!(token.is_retired());
    }
    f.counts(0, 32);
}
#[test]
fn foreign_pending_does_not_touch_other_operation() {
    let f = Fixture::new();
    let mut a = f.vm();
    start(&mut a, "(wait-value)");
    waiting(&mut a);
    let token = f.token(0);
    let foreign = token.clone();
    let mut b = f.vm_with(move |_, _| Ok(HostOutcome::Pending(foreign.clone())));
    start(&mut b, "(wait-value)");
    assert_eq!(finish(&mut b).unwrap_err().kind, ErrorKind::Host);
    assert_eq!(token.state(), PendingState::Pending);
    f.counts(0, 0);
    assert!(token.succeed(vec![integer(42)]).unwrap());
    assert_eq!(finish(&mut a).unwrap().values, ["42"]);

    let f = Fixture::new();
    let first = Arc::new(Mutex::new(None::<PendingToken>));
    let (tokens, cancels, closes) = (f.tokens.clone(), f.cancels.clone(), f.closes.clone());
    let function = NativeFunction::asynchronous(0, 0, move |context, _| {
        let mut first = first.lock().unwrap();
        if let Some(token) = first.as_ref() {
            return Ok(HostOutcome::Pending(token.clone()));
        }
        let (cancels, closes) = (cancels.clone(), closes.clone());
        let token = context.pending(
            Duration::from_nanos(10),
            move || {
                cancels.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
            move || {
                closes.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
        )?;
        tokens.lock().unwrap().push(token.clone());
        *first = Some(token.clone());
        Ok(HostOutcome::Pending(token))
    })
    .unwrap();
    let mut engine = Engine::new(EngineConfig {
        clock: Some(f.clock.clone()),
        native_libraries: vec![
            NativeLibrary::new(
                "parrot async",
                vec![1],
                BTreeMap::from([("wait-value".into(), function)]),
            )
            .unwrap(),
        ],
        ..Default::default()
    });
    let a = engine.start(&format!("{IMPORT}(wait-value)")).unwrap();
    java_engine::fiber_waiting(&a);
    let b = engine.start(&format!("{IMPORT}(wait-value)")).unwrap();
    assert_eq!(
        java_engine::fiber_finish(&b).unwrap_err().kind,
        ErrorKind::Host
    );
    assert_eq!(f.token(0).state(), PendingState::Pending);
    f.counts(0, 0);
    assert!(f.token(0).succeed(vec![integer(42)]).unwrap());
    assert_eq!(java_engine::fiber_finish(&a).unwrap().values, ["42"]);
    f.counts(0, 1);
    engine.close().unwrap();
}
#[test]
fn abandoned_registrations_are_retired() {
    let f = Fixture::new();
    for mode in 0..3 {
        let (tokens, cancels, closes) = (f.tokens.clone(), f.cancels.clone(), f.closes.clone());
        let mut vm = f.vm_with(move |context, _| {
            let (cancels, closes) = (cancels.clone(), closes.clone());
            let token = context.pending(
                Duration::from_nanos(10),
                move || {
                    cancels.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                },
                move || {
                    closes.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                },
            )?;
            tokens.lock().unwrap().push(token.clone());
            match mode {
                0 => Ok(HostOutcome::Done(vec![
                    context.import(&Datum::Boolean(true))?,
                ])),
                1 => Err(Error::host(std::io::Error::other("failure"))),
                _ => {
                    context.pending(Duration::from_nanos(10), || Ok(()), || Ok(()))?;
                    Ok(HostOutcome::Pending(token))
                }
            }
        });
        start(&mut vm, "(wait-value)");
        assert_eq!(finish(&mut vm).unwrap_err().kind, ErrorKind::Host);
        assert_eq!(f.token(mode).state(), PendingState::Abandoned);
    }
    f.counts(3, 3);
}
#[test]
fn hook_failures_do_not_skip_cleanup() {
    let f = Fixture::new();
    let (cancels, closes, tokens) = (f.cancels.clone(), f.closes.clone(), f.tokens.clone());
    let mut vm = f.vm_with(move |c, _| {
        let (cancels, closes) = (cancels.clone(), closes.clone());
        let token = c.pending(
            Duration::from_nanos(10),
            move || {
                cancels.fetch_add(1, Ordering::SeqCst);
                Err(Error::new(ErrorKind::Host, "cancel failed"))
            },
            move || {
                closes.fetch_add(1, Ordering::SeqCst);
                Err(Error::host(std::io::Error::other("close failed")))
            },
        )?;
        tokens.lock().unwrap().push(token.clone());
        Ok(HostOutcome::Pending(token))
    });
    start(&mut vm, "(wait-value)");
    waiting(&mut vm);
    vm.cancel();
    let error = finish(&mut vm).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Cancelled);
    assert_eq!(vm.cleanup_failures().len(), 2);
    assert_eq!(error.suppressed.len(), 1);
    f.counts(1, 1);
    vm.abort().unwrap();
    f.counts(1, 1);
}
#[test]
fn failed_close_cannot_be_success() {
    let f = Fixture::new();
    let tokens = f.tokens.clone();
    let mut vm = f.vm_with(move |c, _| {
        let token = c.pending(
            Duration::from_nanos(10),
            || Ok(()),
            || Err(Error::host(std::io::Error::other("close failed"))),
        )?;
        tokens.lock().unwrap().push(token.clone());
        Ok(HostOutcome::Pending(token))
    });
    start(&mut vm, "(wait-value)");
    waiting(&mut vm);
    assert!(f.token(0).succeed(vec![integer(42)]).unwrap());
    assert_eq!(finish(&mut vm).unwrap_err().kind, ErrorKind::Host);
    assert_eq!(vm.cleanup_failures().len(), 1);
}
#[test]
fn bodies_and_cleanup_cannot_reenter() {
    for hook in [false, true] {
        let f = Fixture::new();
        let mut vm = f.vm_with(move |c, _| {
            if !hook {
                return Vm::new(Limits::default()).map(|_| HostOutcome::Done(vec![]));
            }
            let token = c.pending(
                Duration::from_nanos(10),
                || Ok(()),
                || Vm::new(Limits::default()).map(|_| ()),
            )?;
            token.succeed(vec![Datum::Boolean(true)])?;
            Ok(HostOutcome::Pending(token))
        });
        start(&mut vm, "(wait-value)");
        assert_eq!(finish(&mut vm).unwrap_err().kind, ErrorKind::Host);
    }
    assert_eq!(Vm::default().eval("42").unwrap().values, ["42"]);
}
#[test]
fn clock_wraparound_and_excessive_duration() {
    let f = Fixture::new();
    f.clock.0.store(i64::MAX as u64 - 5, Ordering::SeqCst);
    let mut vm = f.vm();
    start(&mut vm, "(wait-value)");
    waiting(&mut vm);
    let token = f.token(0);
    assert_eq!(token.remaining(), Duration::from_nanos(10));
    f.clock.0.fetch_add(9, Ordering::SeqCst);
    assert_eq!(token.remaining(), Duration::from_nanos(1));
    assert!(token.succeed(vec![Datum::Boolean(true)]).unwrap());
    assert_eq!(finish(&mut vm).unwrap().values, ["#t"]);
    let f = Fixture::new();
    f.clock.0.store(u64::MAX - 5, Ordering::SeqCst);
    let mut vm = f.vm();
    start(&mut vm, "(wait-value)");
    waiting(&mut vm);
    f.clock.0.store(3, Ordering::SeqCst);
    assert_eq!(f.token(0).remaining(), Duration::from_nanos(1));
    vm.abort().unwrap();
    for timeout in [
        Duration::from_secs(i64::MAX as u64),
        Duration::from_nanos(i64::MAX as u64 / 4 + 1),
    ] {
        let mut vm = f.vm_with(move |c, _| {
            Ok(HostOutcome::Pending(c.pending(
                timeout,
                || Ok(()),
                || Ok(()),
            )?))
        });
        start(&mut vm, "(wait-value)");
        assert_eq!(finish(&mut vm).unwrap_err().kind, ErrorKind::Host);
    }
}
#[test]
fn custom_port_callback_can_suspend() {
    let f = Fixture::new();
    let mut vm = f.vm();
    vm.start("(import (rnrs) (rnrs mutable-strings) (parrot async)) (define p (make-custom-textual-input-port \"async\" (lambda (b s n) (string-set! b s (wait-value)) 1) #f #f #f)) (char->integer (get-char p))").unwrap();
    waiting(&mut vm);
    assert!(f.token(0).succeed(vec![Datum::Character('A')]).unwrap());
    assert_eq!(finish(&mut vm).unwrap().values, ["65"]);
    f.counts(0, 1);
}
#[test]
fn blocking_embedding_waits_for_scheduled_callback() {
    let f = Fixture::new();
    let closes = f.closes.clone();
    let cancels = f.cancels.clone();
    let worker = Arc::new(Mutex::new(None));
    let saved = worker.clone();
    let mut vm = f.vm_with(move |c, _| {
        let (closes, cancels) = (closes.clone(), cancels.clone());
        let token = c.pending(
            Duration::from_secs(2),
            move || {
                cancels.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
            move || {
                closes.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
        )?;
        let callback = token.clone();
        *saved.lock().unwrap() = Some(spawn_callback(move || {
            std::thread::sleep(Duration::from_millis(20));
            assert!(callback.succeed(vec![integer(41)]).unwrap());
        }));
        Ok(HostOutcome::Pending(token))
    });
    assert_eq!(
        vm.eval(&format!("{IMPORT}(+ 1 (wait-value))"))
            .unwrap()
            .values,
        ["42"]
    );
    worker.lock().unwrap().take().unwrap().join().unwrap();
    f.counts(0, 1);
}
#[test]
fn arity_never_submits() {
    let f = Fixture::new();
    let calls = Arc::new(AtomicUsize::new(0));
    let observed = calls.clone();
    let mut vm = f.vm_with(move |_, _| {
        observed.fetch_add(1, Ordering::SeqCst);
        Ok(HostOutcome::Done(vec![]))
    });
    start(&mut vm, "(wait-value 1)");
    assert_eq!(finish(&mut vm).unwrap_err().kind, ErrorKind::Arity);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert!(f.tokens.lock().unwrap().is_empty());
}
#[test]
fn budget_after_submission_retires_operation() {
    let f = Fixture::new();
    let mut vm = f.vm();
    start(&mut vm, "(wait-value)");
    waiting(&mut vm);
    let steps = vm.statistics().instructions;
    vm.abort().unwrap();
    f.counts(1, 1);
    let mut vm = Vm::new(Limits {
        instructions: steps,
        ..Default::default()
    })
    .unwrap();
    let (tokens, cancels, closes) = (f.tokens.clone(), f.cancels.clone(), f.closes.clone());
    vm.set_clock(f.clock.clone()).unwrap();
    vm.add_native_library(
        NativeLibrary::new(
            "parrot async",
            vec![1],
            BTreeMap::from([(
                "wait-value".into(),
                NativeFunction::asynchronous(0, 0, move |c, _| {
                    let (cancels, closes) = (cancels.clone(), closes.clone());
                    let token = c.pending(
                        Duration::from_nanos(10),
                        move || {
                            cancels.fetch_add(1, Ordering::SeqCst);
                            Ok(())
                        },
                        move || {
                            closes.fetch_add(1, Ordering::SeqCst);
                            Ok(())
                        },
                    )?;
                    tokens.lock().unwrap().push(token.clone());
                    Ok(HostOutcome::Pending(token))
                })
                .unwrap(),
            )]),
        )
        .unwrap(),
    )
    .unwrap();
    start(&mut vm, "(wait-value)");
    assert_eq!(finish(&mut vm).unwrap_err().kind, ErrorKind::Resource);
    assert_eq!(vm.statistics().instructions, steps);
    f.counts(2, 2);
    assert!(f.token(1).is_retired());
}
#[test]
fn cancellation_completion_race_retires_once() {
    let f = Fixture::new();
    for iteration in 0..32 {
        let mut vm = f.vm();
        start(&mut vm, "(wait-value) (wait-value)");
        waiting(&mut vm);
        let token = f.token(iteration);
        let callback = token.clone();
        let go = Arc::new(Barrier::new(2));
        let saved = go.clone();
        let worker = spawn_callback(move || {
            saved.wait();
            callback.succeed(vec![Datum::Boolean(true)]).unwrap()
        });
        go.wait();
        vm.cancel();
        assert_eq!(finish(&mut vm).unwrap_err().kind, ErrorKind::Cancelled);
        worker.join().unwrap();
        assert!(token.is_retired());
        assert_eq!(f.closes.load(Ordering::SeqCst), iteration + 1);
        assert_eq!(f.tokens.lock().unwrap().len(), iteration + 1);
        assert!(!token.succeed(vec![]).unwrap());
    }
}
#[test]
fn expansion_rejects_pending_without_cancelling_caller() {
    let f = Fixture::new();
    let mut vm = f.vm();
    let cancel = Cancellation::default();
    vm.set_cancellation(cancel.clone()).unwrap();
    let error = vm
        .start(&format!(
            "{IMPORT}(define-syntax m (lambda (s) (wait-value))) (m)"
        ))
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Unsupported);
    assert!(!cancel.is_cancelled());
    f.counts(1, 1);
    assert_eq!(vm.eval("42").unwrap().values, ["42"]);
}

#[test]
fn nested_pending_expansion_is_retired_and_outer_handler_remains_valid() {
    let f = Fixture::new();
    let mut vm = f.vm();
    vm.add_library_source("(library (inner) (export inner) (import (rnrs) (for (parrot async) expand)) (define-syntax inner (lambda (stx) (wait-value) #'0)))").unwrap();
    let source = "(import (rnrs) (for (rnrs eval) expand)) (define-syntax outer (lambda (stx) (let ((caught (guard (c ((implementation-restriction-violation? c) #t)) (eval '(inner) (environment '(rnrs) '(inner)))))) (datum->syntax #'outer caught)))) (outer)";
    assert_eq!(vm.eval_named("pending.ss", source).unwrap().values, ["#t"]);
    f.counts(1, 1);
    assert_eq!(f.tokens.lock().unwrap().len(), 1);
    assert!(!f.token(0).succeed(vec![integer(99)]).unwrap());
}

#[test]
fn completed_invocations_return_typed_values() {
    let f = Fixture::new();
    let mut vm = f.vm_with(|context, _| {
        Ok(HostOutcome::Done(vec![
            context.import(&Datum::Boolean(true))?,
        ]))
    });
    assert_eq!(
        vm.eval(&format!("{IMPORT}(wait-value)")).unwrap().values,
        ["#t"]
    );
}
#[test]
fn drop_retires_pending_once() {
    let f = Fixture::new();
    let mut vm = f.vm();
    start(&mut vm, "(wait-value)");
    waiting(&mut vm);
    let token = f.token(0);
    drop(vm);
    f.counts(1, 1);
    assert!(token.is_retired());
    assert!(!token.succeed(vec![]).unwrap());
}
