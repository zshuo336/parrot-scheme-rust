use super::*;
use parrot_scheme_rust::{Engine, EngineConfig, Fiber, FiberState};

pub(super) fn configuration(f: &Fixture) -> EngineConfig {
    let (tokens, cancels, closes) = (f.tokens.clone(), f.cancels.clone(), f.closes.clone());
    let function = NativeFunction::asynchronous(0, 0, move |c, _| {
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
    .unwrap();
    EngineConfig {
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
    }
}
pub(super) fn fiber_waiting(fiber: &Fiber) {
    for _ in 0..10_000 {
        if fiber.run_slice(128).unwrap() == FiberState::Waiting {
            return;
        }
        assert!(!fiber.is_terminal());
    }
    panic!("Fiber did not suspend");
}
pub(super) fn fiber_finish(fiber: &Fiber) -> Result<Evaluation> {
    for _ in 0..10_000 {
        if fiber.is_terminal() {
            return fiber.result();
        }
        fiber.run_slice(256)?;
    }
    panic!("Fiber did not terminate");
}

fn probe_engine(
    body: impl Fn(&mut NativeContext<'_>, &[Root]) -> Result<HostOutcome> + Send + Sync + 'static,
) -> Engine {
    Engine::new(EngineConfig {
        native_libraries: vec![
            NativeLibrary::new(
                "parrot async",
                vec![1],
                BTreeMap::from([(
                    "wait-value".into(),
                    NativeFunction::asynchronous(0, 0, body).unwrap(),
                )]),
            )
            .unwrap(),
        ],
        ..Default::default()
    })
}

// 对应 testkit/FiberProbe 的六个完整公开 API 场景，使用同一 Engine 的 Fiber。
#[test]
fn probe_slices() {
    let mut engine = Engine::default();
    let a = engine
        .start_named(
            "a.ss",
            "(let loop ((n 1000) (s 0)) (if (= n 0) s (loop (- n 1) (+ s n))))",
        )
        .unwrap();
    let b = engine.start_named("b.ss", "(+ 40 2)").unwrap();
    for _ in 0..10_000 {
        if a.is_terminal() && b.is_terminal() {
            break;
        }
        for fiber in [&a, &b] {
            if !fiber.is_terminal() {
                let before = fiber.statistics().instructions;
                fiber.run_slice(13).unwrap();
                assert!(fiber.statistics().instructions - before <= 13);
            }
        }
    }
    assert!(a.is_terminal() && b.is_terminal());
    assert_eq!(a.result().unwrap().values, ["500500"]);
    assert_eq!(b.result().unwrap().values, ["42"]);
    assert!(a.result().unwrap().statistics.max_frames <= 2);
    engine.close().unwrap();
}

#[test]
fn probe_callback_handoff() {
    let tokens = Arc::new(Mutex::new(Vec::<PendingToken>::new()));
    let closer = Arc::new(Mutex::new(None));
    let closes = Arc::new(AtomicUsize::new(0));
    let (published, closing, count) = (tokens.clone(), closer.clone(), closes.clone());
    let mut engine = probe_engine(move |c, _| {
        let (closing, count) = (closing.clone(), count.clone());
        let token = c.pending(
            Duration::from_secs(5),
            || Ok(()),
            move || {
                *closing.lock().unwrap() = Some(std::thread::current().id());
                count.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
        )?;
        published.lock().unwrap().push(token.clone());
        Ok(HostOutcome::Pending(token))
    });
    let fiber = engine
        .start_named("handoff.ss", &format!("{IMPORT}(+ 1 (wait-value))"))
        .unwrap();
    fiber_waiting(&fiber);
    let before = fiber.statistics().instructions;
    for _ in 0..10 {
        assert_eq!(fiber.run_slice(1).unwrap(), FiberState::Waiting);
    }
    assert_eq!(fiber.statistics().instructions, before);
    let token = tokens.lock().unwrap()[0].clone();
    let callback_token = token.clone();
    let callback = spawn_callback(move || callback_token.succeed(vec![integer(41)]).unwrap());
    assert!(engine.await_work(Duration::from_secs(5)).unwrap());
    assert!(callback.join().unwrap());
    assert!(closer.lock().unwrap().is_none());
    assert_eq!(fiber.state(), FiberState::Waiting);
    assert_eq!(fiber_finish(&fiber).unwrap().values, ["42"]);
    assert_eq!(*closer.lock().unwrap(), Some(std::thread::current().id()));
    assert_eq!(closes.load(Ordering::SeqCst), 1);
    assert!(!token.succeed(vec![Datum::Boolean(false)]).unwrap());
    engine.close().unwrap();
}

#[test]
fn probe_immediate_multiple_values() {
    let closes = Arc::new(AtomicUsize::new(0));
    let observed = closes.clone();
    let mut engine = probe_engine(move |c, _| {
        let observed = observed.clone();
        let token = c.pending(
            Duration::from_secs(5),
            || Ok(()),
            move || {
                observed.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
        )?;
        assert!(token.succeed(vec![integer(2), integer(3)])?);
        Ok(HostOutcome::Pending(token))
    });
    let fiber = engine
        .start_named(
            "multiple.ss",
            &format!("{IMPORT}(call-with-values wait-value list)"),
        )
        .unwrap();
    assert_eq!(fiber_finish(&fiber).unwrap().values, ["(2 3)"]);
    assert_eq!(closes.load(Ordering::SeqCst), 1);
    engine.close().unwrap();
}

#[test]
fn probe_timeout() {
    let cancels = Arc::new(AtomicUsize::new(0));
    let closes = Arc::new(AtomicUsize::new(0));
    let (cancel, close) = (cancels.clone(), closes.clone());
    let mut engine = probe_engine(move |c, _| {
        let (cancel, close) = (cancel.clone(), close.clone());
        Ok(HostOutcome::Pending(c.pending(
            Duration::ZERO,
            move || {
                cancel.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
            move || {
                close.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
        )?))
    });
    let fiber = engine
        .start_named("timeout.ss", &format!("{IMPORT}(wait-value)"))
        .unwrap();
    assert_eq!(
        fiber_finish(&fiber).unwrap_err().kind,
        ErrorKind::HostTimeout
    );
    assert_eq!(cancels.load(Ordering::SeqCst), 1);
    assert_eq!(closes.load(Ordering::SeqCst), 1);
    engine.close().unwrap();
}

#[test]
fn probe_cancellation() {
    let f = Fixture::new();
    let mut engine = Engine::new(configuration(&f));
    let fiber = engine
        .start_named(
            "cancel.ss",
            &format!("{IMPORT}(guard (e (else 'caught)) (wait-value) (wait-value))"),
        )
        .unwrap();
    fiber_waiting(&fiber);
    fiber.cancel();
    assert_eq!(fiber_finish(&fiber).unwrap_err().kind, ErrorKind::Cancelled);
    assert_eq!(fiber.state(), FiberState::Cancelled);
    assert_eq!(f.tokens.lock().unwrap().len(), 1);
    f.counts(1, 1);
    assert!(!f.token(0).succeed(vec![Datum::Boolean(true)]).unwrap());
    engine.close().unwrap();
}

#[test]
fn probe_failure_recovery() {
    let f = Fixture::new();
    let mut engine = Engine::new(configuration(&f));
    let fiber = engine
        .start_named(
            "failure.ss",
            &format!(
                "{IMPORT}(define events '()) (define (add x) (set! events (cons x events))) \
        (let ((value (guard (e ((assertion-violation? e) 'caught)) \
        (dynamic-wind (lambda () (add 'before)) wait-value (lambda () (add 'after)))))) \
        (list value events))"
            ),
        )
        .unwrap();
    fiber_waiting(&fiber);
    assert!(
        f.token(0)
            .fail(Error::new(ErrorKind::Host, "expected probe failure"))
    );
    assert_eq!(
        fiber_finish(&fiber).unwrap().values,
        ["(caught (after before))"]
    );
    f.counts(0, 1);
    engine.close().unwrap();
}
#[test]
fn engine_fiber_capacity_and_terminal_release() {
    let mut engine = Engine::default();
    let live: Vec<_> = (0..4).map(|_| engine.start("42").unwrap()).collect();
    assert_eq!(engine.start("42").err().unwrap().kind, ErrorKind::State);
    assert_eq!(fiber_finish(&live[0]).unwrap().values, ["42"]);
    assert_eq!(
        fiber_finish(&engine.start("43").unwrap()).unwrap().values,
        ["43"]
    );
    engine.close().unwrap();
    engine.close().unwrap();
    for fiber in live.iter().skip(1) {
        assert_eq!(fiber.state(), FiberState::Cancelled);
    }
    assert_eq!(engine.start("42").err().unwrap().kind, ErrorKind::State);
}
#[test]
fn terminal_fibers_never_execute_again() {
    let mut engine = Engine::default();
    let fiber = engine.start("42").unwrap();
    assert_eq!(fiber.run_slice(0).unwrap_err().kind, ErrorKind::Range);
    assert_eq!(fiber.state(), FiberState::Ready);
    assert_eq!(fiber.result().unwrap_err().kind, ErrorKind::State);
    assert_eq!(fiber_finish(&fiber).unwrap().values, ["42"]);
    let steps = fiber.statistics().instructions;
    assert_eq!(fiber.run_slice(100).unwrap(), FiberState::Succeeded);
    fiber.close().unwrap();
    assert_eq!(steps, fiber.statistics().instructions);
}
#[test]
fn owner_wait_observes_without_dispatching() {
    let f = Fixture::new();
    let mut engine = Engine::new(configuration(&f));
    let fiber = engine.start(&format!("{IMPORT}(wait-value)")).unwrap();
    assert!(engine.await_work(Duration::ZERO).unwrap());
    fiber_waiting(&fiber);
    assert!(!engine.await_work(Duration::ZERO).unwrap());
    assert!(f.token(0).succeed(vec![Datum::Boolean(true)]).unwrap());
    let before = fiber.statistics().instructions;
    assert!(engine.await_work(Duration::ZERO).unwrap());
    assert_eq!(before, fiber.statistics().instructions);
    f.counts(0, 0);
    assert_eq!(fiber_finish(&fiber).unwrap().values, ["#t"]);
    assert!(!engine.await_work(Duration::from_secs(1)).unwrap());
    let fiber = engine.start(&format!("{IMPORT}(wait-value)")).unwrap();
    fiber_waiting(&fiber);
    f.clock.0.fetch_add(10, Ordering::SeqCst);
    assert!(engine.await_work(Duration::ZERO).unwrap());
    f.counts(0, 1);
    assert_eq!(
        fiber_finish(&fiber).unwrap_err().kind,
        ErrorKind::HostTimeout
    );
    let fiber = engine.start(&format!("{IMPORT}(wait-value)")).unwrap();
    fiber_waiting(&fiber);
    fiber.cancel();
    assert!(engine.await_work(Duration::ZERO).unwrap());
    assert_eq!(fiber_finish(&fiber).unwrap_err().kind, ErrorKind::Cancelled);
}
#[test]
fn any_fiber_completion_wakes_owner() {
    for before in [true, false] {
        let f = Fixture::new();
        let mut engine = Engine::new(configuration(&f));
        let a = engine.start(&format!("{IMPORT}(wait-value)")).unwrap();
        let b = engine.start(&format!("{IMPORT}(wait-value)")).unwrap();
        fiber_waiting(&a);
        fiber_waiting(&b);
        let token = f.token(1);
        let worker = if before {
            assert!(token.succeed(vec![integer(42)]).unwrap());
            None
        } else {
            Some(spawn_callback(move || {
                token.succeed(vec![integer(42)]).unwrap()
            }))
        };
        assert!(engine.await_work(Duration::from_secs(2)).unwrap());
        if let Some(worker) = worker {
            assert!(worker.join().unwrap());
        }
        assert_eq!(a.state(), FiberState::Waiting);
        assert_eq!(b.state(), FiberState::Waiting);
        assert_eq!(fiber_finish(&b).unwrap().values, ["42"]);
        assert!(!engine.await_work(Duration::ZERO).unwrap());
    }
}
#[test]
fn owner_wait_nearest_real_deadline() {
    let closes = Arc::new(AtomicUsize::new(0));
    let cancels = Arc::new(AtomicUsize::new(0));
    let (closed, cancelled) = (closes.clone(), cancels.clone());
    let function = NativeFunction::asynchronous(0, 0, move |c, _| {
        let (closed, cancelled) = (closed.clone(), cancelled.clone());
        Ok(HostOutcome::Pending(c.pending(
            Duration::from_millis(20),
            move || {
                cancelled.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
            move || {
                closed.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
        )?))
    })
    .unwrap();
    let config = EngineConfig {
        native_libraries: vec![
            NativeLibrary::new(
                "parrot async",
                vec![1],
                BTreeMap::from([("wait-value".into(), function)]),
            )
            .unwrap(),
        ],
        ..Default::default()
    };
    let mut engine = Engine::new(config);
    let fiber = engine.start(&format!("{IMPORT}(wait-value)")).unwrap();
    fiber_waiting(&fiber);
    assert!(engine.await_work(Duration::from_secs(2)).unwrap());
    assert_eq!(closes.load(Ordering::SeqCst), 0);
    assert_eq!(
        fiber_finish(&fiber).unwrap_err().kind,
        ErrorKind::HostTimeout
    );
    assert_eq!(cancels.load(Ordering::SeqCst), 1);
    assert_eq!(closes.load(Ordering::SeqCst), 1);
}
#[test]
fn owner_wait_invalid_duration_and_closed_engine() {
    let mut engine = Engine::default();
    for timeout in [
        Duration::from_secs(i64::MAX as u64),
        Duration::from_nanos(i64::MAX as u64 / 4 + 1),
    ] {
        assert_eq!(
            engine.await_work(timeout).unwrap_err().kind,
            ErrorKind::Range
        );
    }
    engine.close().unwrap();
    assert_eq!(
        engine.await_work(Duration::ZERO).unwrap_err().kind,
        ErrorKind::State
    );
}
#[test]
fn owner_wait_wakes_on_cancellation() {
    let f = Fixture::new();
    let mut engine = Engine::new(configuration(&f));
    let fiber = engine.start(&format!("{IMPORT}(wait-value)")).unwrap();
    fiber_waiting(&fiber);
    let cancellation = fiber.cancellation();
    let worker = spawn_callback(move || cancellation.cancel());
    assert!(engine.await_work(Duration::from_secs(2)).unwrap());
    worker.join().unwrap();
    assert_eq!(fiber_finish(&fiber).unwrap_err().kind, ErrorKind::Cancelled);
    assert_eq!(fiber.state(), FiberState::Cancelled);
    f.counts(1, 1);
}

#[test]
fn owner_wait_consumes_interrupt_without_retiring_pending_operations() {
    let f = Fixture::new();
    let mut engine = Engine::new(configuration(&f));
    let fiber = engine.start(&format!("{IMPORT}(wait-value)")).unwrap();
    fiber_waiting(&fiber);
    let interrupt = parrot_scheme_rust::ThreadInterrupt::current();
    interrupt.interrupt();
    assert_eq!(
        engine.await_work(Duration::from_secs(2)).unwrap_err().kind,
        ErrorKind::Interrupted
    );
    assert!(!interrupt.is_interrupted());
    assert_eq!(f.token(0).state(), PendingState::Pending);
    f.counts(0, 0);
    fiber.cancel();
    assert!(engine.await_work(Duration::from_secs(2)).unwrap());
    assert_eq!(fiber_finish(&fiber).unwrap_err().kind, ErrorKind::Cancelled);
    f.counts(1, 1);
}

#[test]
fn interrupting_blocking_embedding_cancels_and_closes_the_operation() {
    let f = Fixture::new();
    let (entered_tx, entered_rx) = std::sync::mpsc::sync_channel(1);
    let (tokens, cancels, closes) = (f.tokens.clone(), f.cancels.clone(), f.closes.clone());
    let owner = spawn_callback(move || {
        let function = NativeFunction::asynchronous(0, 0, move |c, _| {
            let (cancels, closes) = (cancels.clone(), closes.clone());
            let token = c.pending(
                Duration::from_secs(30),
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
            entered_tx
                .send(parrot_scheme_rust::ThreadInterrupt::current())
                .unwrap();
            Ok(HostOutcome::Pending(token))
        })
        .unwrap();
        let library = NativeLibrary::new(
            "parrot async",
            vec![1],
            BTreeMap::from([("wait-value".into(), function)]),
        )
        .unwrap();
        let mut engine = Engine::new(EngineConfig {
            native_libraries: vec![library],
            ..Default::default()
        });
        let failure = engine
            .evaluate_named("blocking.ss", &format!("{IMPORT}(wait-value)"))
            .unwrap_err();
        assert!(parrot_scheme_rust::ThreadInterrupt::current().take());
        failure.kind
    });
    let interrupt = entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    interrupt.interrupt();
    assert_eq!(owner.join().unwrap(), ErrorKind::Cancelled);
    f.counts(1, 1);
    assert!(!f.token(0).succeed(vec![integer(1)]).unwrap());
}
#[test]
fn fatal_cleanup_is_uncatchable_and_keeps_payload() {
    let f = Fixture::new();
    let fatal = Arc::new("fatal cleanup".to_string());
    let saved = fatal.clone();
    let tokens = f.tokens.clone();
    let mut vm = f.vm_with(move |c, _| {
        let saved = saved.clone();
        let token = c.pending(
            Duration::from_nanos(10),
            || Ok(()),
            move || std::panic::panic_any(saved),
        )?;
        tokens.lock().unwrap().push(token.clone());
        Ok(HostOutcome::Pending(token))
    });
    start(&mut vm, "(guard (e (else 'caught)) (wait-value))");
    waiting(&mut vm);
    assert!(f.token(0).succeed(vec![integer(42)]).unwrap());
    let failure = finish(&mut vm).unwrap_err();
    assert_eq!(failure.kind, ErrorKind::Fatal);
    assert!(!vm.is_running());
    assert_eq!(vm.cleanup_failures().len(), 1);
    failure
        .cause
        .as_ref()
        .unwrap()
        .downcast_ref::<parrot_scheme_rust::FatalPanic>()
        .unwrap()
        .with_payload::<Arc<String>, _>(|payload| assert!(Arc::ptr_eq(payload.unwrap(), &fatal)));
}
#[test]
fn fatal_abandoned_cleanup_precedes_host_failure() {
    let f = Fixture::new();
    let (tokens, cancels, closes) = (f.tokens.clone(), f.cancels.clone(), f.closes.clone());
    let fatal = Arc::new("fatal abandoned close".to_string());
    let saved = fatal.clone();
    let mut vm = f.vm_with(move |c, _| {
        let (cancels, closes, saved) = (cancels.clone(), closes.clone(), saved.clone());
        let token = c.pending(
            Duration::from_nanos(10),
            move || {
                cancels.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
            move || {
                closes.fetch_add(1, Ordering::SeqCst);
                std::panic::panic_any(saved)
            },
        )?;
        tokens.lock().unwrap().push(token);
        Err(Error::host(std::io::Error::other(
            "recoverable body failure",
        )))
    });
    start(&mut vm, "(guard (e (else 'caught)) (wait-value))");
    let failure = finish(&mut vm).unwrap_err();
    assert_eq!(failure.kind, ErrorKind::Fatal);
    f.counts(1, 1);
    assert_eq!(failure.suppressed.len(), 1);
    assert_eq!(failure.suppressed[0].kind, ErrorKind::Host);
    assert!(f.token(0).is_retired());
    failure
        .cause
        .as_ref()
        .unwrap()
        .downcast_ref::<parrot_scheme_rust::FatalPanic>()
        .unwrap()
        .with_payload::<Arc<String>, _>(|payload| assert!(Arc::ptr_eq(payload.unwrap(), &fatal)));
}
#[test]
fn engine_close_continues_after_fatal_hooks() {
    let f = Fixture::new();
    let (tokens, cancels, closes) = (f.tokens.clone(), f.cancels.clone(), f.closes.clone());
    let function = NativeFunction::asynchronous(0, 0, move |c, _| {
        let (cancels, closes) = (cancels.clone(), closes.clone());
        let token = c.pending(
            Duration::from_nanos(10),
            move || {
                cancels.fetch_add(1, Ordering::SeqCst);
                panic!("cancel")
            },
            move || {
                closes.fetch_add(1, Ordering::SeqCst);
                panic!("close")
            },
        )?;
        tokens.lock().unwrap().push(token.clone());
        Ok(HostOutcome::Pending(token))
    })
    .unwrap();
    let mut config = configuration(&f);
    config.native_libraries = vec![
        NativeLibrary::new(
            "parrot async",
            vec![1],
            BTreeMap::from([("wait-value".into(), function)]),
        )
        .unwrap(),
    ];
    let mut engine = Engine::new(config);
    let first = engine.start(&format!("{IMPORT}(wait-value)")).unwrap();
    let second = engine.start(&format!("{IMPORT}(wait-value)")).unwrap();
    fiber_waiting(&first);
    fiber_waiting(&second);
    assert_eq!(engine.close().unwrap_err().kind, ErrorKind::Fatal);
    f.counts(2, 2);
    for fiber in [&first, &second] {
        assert_eq!(fiber.state(), FiberState::Failed);
        assert_eq!(fiber.cleanup_failures().len(), 2);
    }
    assert!(
        f.tokens
            .lock()
            .unwrap()
            .iter()
            .all(PendingToken::is_retired)
    );
    engine.close().unwrap();
}
