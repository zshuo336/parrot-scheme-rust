#![cfg(feature = "std")]

use parrot_scheme_rust::host_execution::{HostExecution, ManagedScope};
use parrot_scheme_rust::{AwaitError, EngineConfig, Error, ErrorKind, FiberState, SchemeExecutor};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, mpsc};
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(5);
const BUDGET: u64 = 1_000_000_000;
fn executor() -> SchemeExecutor {
    SchemeExecutor::new(EngineConfig::default(), 4, 1, 31).unwrap()
}
fn arguments() -> Vec<String> {
    vec!["managed.ss".into()]
}
fn stop(executor: &SchemeExecutor) {
    executor.close();
    assert!(executor.await_termination(WAIT).unwrap());
    assert!(executor.termination_failure().is_none());
}
#[test]
fn scope_retires_on_terminal_owner_before_success_is_visible() {
    let executor = executor();
    let retired = Arc::new(AtomicUsize::new(0));
    let observed = retired.clone();
    let handle = HostExecution::submit_managed(
        &executor,
        "(+ 20 22)",
        BUDGET,
        arguments(),
        move |fiber, cancelled| {
            let owner = std::thread::current().id();
            assert_eq!(fiber.state(), FiberState::Ready);
            assert!(!cancelled());
            Ok(ManagedScope::new(
                || panic!("completed execution revoked"),
                move |fiber| {
                    assert_eq!(std::thread::current().id(), owner);
                    assert!(fiber.is_terminal());
                    observed.fetch_add(1, SeqCst);
                    Ok(())
                },
            ))
        },
    )
    .unwrap();
    assert_eq!(handle.wait(WAIT).unwrap().values, ["42"]);
    assert_eq!(retired.load(SeqCst), 1);
    assert!(!handle.cancel().unwrap());
    handle.close().unwrap();
    assert_eq!(retired.load(SeqCst), 1);
    stop(&executor);
}
#[test]
fn off_owner_cancel_revokes_before_returning_and_owner_retires_once() {
    let executor = executor();
    let (ready, opened) = mpsc::channel();
    let revoked = Arc::new(AtomicUsize::new(0));
    let retired = Arc::new(AtomicUsize::new(0));
    let (seen_revoke, seen_close) = (revoked.clone(), retired.clone());
    let handle = HostExecution::submit_managed(
        &executor,
        "(let loop () (loop))",
        BUDGET,
        arguments(),
        move |_, _| {
            let owner = std::thread::current().id();
            ready.send(()).unwrap();
            let completed = seen_revoke.clone();
            Ok(ManagedScope::new(
                move || {
                    assert_ne!(std::thread::current().id(), owner);
                    seen_revoke.fetch_add(1, SeqCst);
                    Ok(())
                },
                move |fiber| {
                    assert_eq!(std::thread::current().id(), owner);
                    assert!(fiber.is_terminal());
                    assert_eq!(completed.load(SeqCst), 1);
                    seen_close.fetch_add(1, SeqCst);
                    Ok(())
                },
            ))
        },
    )
    .unwrap();
    opened.recv_timeout(WAIT).unwrap();
    assert!(handle.cancel().unwrap());
    assert_eq!(revoked.load(SeqCst), 1);
    assert!(
        matches!(handle.wait(WAIT), Err(AwaitError::Failure(error)) if error.kind == ErrorKind::Cancelled)
    );
    assert_eq!(retired.load(SeqCst), 1);
    assert!(!handle.cancel().unwrap());
    assert_eq!(revoked.load(SeqCst), 1);
    stop(&executor);
}
#[test]
fn compile_and_open_failure_preserve_capacity() {
    let executor = executor();
    let opened = Arc::new(AtomicUsize::new(0));
    let seen = opened.clone();
    let invalid =
        HostExecution::submit_managed(&executor, "(", BUDGET, arguments(), move |_, _| {
            seen.fetch_add(1, SeqCst);
            panic!("invalid source reached enrollment")
        })
        .unwrap();
    assert!(
        matches!(invalid.wait(WAIT), Err(AwaitError::Failure(error)) if error.kind == ErrorKind::Reader)
    );
    assert_eq!(opened.load(SeqCst), 0);
    let problem = Error::host(std::io::Error::other("denied"));
    let expected = problem.cause.clone().unwrap();
    let failed =
        HostExecution::submit_managed(&executor, "42", BUDGET, arguments(), move |_, _| {
            Err(problem)
        })
        .unwrap();
    assert!(
        matches!(failed.wait(WAIT), Err(AwaitError::Failure(error)) if error.kind==ErrorKind::Host && parrot_scheme_rust::ErrorCause::ptr_eq(error.cause.as_ref().unwrap(), &expected))
    );
    assert_eq!(
        executor.submit("42").unwrap().wait(WAIT).unwrap().values,
        ["42"]
    );
    stop(&executor);
}
#[test]
fn failed_retirement_is_published_as_failure() {
    let executor = executor();
    let problem = Error::host(std::io::Error::other("retirement failed"));
    let expected = problem.cause.clone().unwrap();
    let handle =
        HostExecution::submit_managed(&executor, "42", BUDGET, arguments(), move |_, _| {
            Ok(ManagedScope::new(|| Ok(()), move |_| Err(problem)))
        })
        .unwrap();
    assert!(
        matches!(handle.wait(WAIT),Err(AwaitError::Failure(error)) if error.kind==ErrorKind::Host && parrot_scheme_rust::ErrorCause::ptr_eq(error.cause.as_ref().unwrap(), &expected))
    );
    stop(&executor);
}

#[test]
fn failed_revoke_still_cancels_and_retires() {
    let executor = executor();
    let (send, ready) = mpsc::channel();
    let (retired, done) = mpsc::channel();
    let handle = HostExecution::submit_managed(
        &executor,
        "(let loop () (loop))",
        BUDGET,
        arguments(),
        move |_, _| {
            send.send(()).unwrap();
            Ok(ManagedScope::new(
                || Err(Error::new(ErrorKind::Io, "revoke failed")),
                move |fiber| {
                    assert!(fiber.is_terminal());
                    retired.send(()).unwrap();
                    Ok(())
                },
            ))
        },
    )
    .unwrap();
    ready.recv_timeout(WAIT).unwrap();
    assert_eq!(handle.cancel().unwrap_err().kind, ErrorKind::Io);
    assert!(handle.is_cancellation_requested());
    assert!(
        matches!(handle.wait(WAIT),Err(AwaitError::Failure(error)) if error.kind==ErrorKind::Cancelled)
    );
    done.recv_timeout(WAIT).unwrap();
    stop(&executor);
}

#[test]
fn enrollment_reentry_is_rejected_without_deadlock() {
    let executor = executor();
    let (send, receive) = mpsc::channel::<HostExecution>();
    let handle =
        HostExecution::submit_managed(&executor, "42", BUDGET, arguments(), move |_, _| {
            let nested = receive.recv_timeout(WAIT).unwrap();
            assert_eq!(nested.cancel().unwrap_err().kind, ErrorKind::State);
            assert!(!nested.is_cancellation_requested());
            Ok(ManagedScope::new(|| Ok(()), |_| Ok(())))
        })
        .unwrap();
    send.send(handle.clone()).unwrap();
    assert_eq!(handle.wait(WAIT).unwrap().values, ["42"]);
    stop(&executor);
}
