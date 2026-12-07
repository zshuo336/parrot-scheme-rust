#![cfg(feature = "std")]

use parrot_scheme_rust::host_contract::{
    Declaration, Effect, HostFunctionSpec, Kind, Schema, ThreadPolicy,
};
use parrot_scheme_rust::host_registry::{
    HostAuthority, HostIdentity, HostRegistry, RegisteredOutcome,
};
use parrot_scheme_rust::{
    Clock, Datum, Engine, EngineConfig, ErrorKind, FiberState, NativeLibrary, Number,
};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, mpsc};
use std::time::Duration;

struct Manual;
impl Clock for Manual {
    fn now(&self) -> u64 {
        0
    }
}
fn run(values: Option<Vec<Option<Datum>>>, arity: usize, expect: Option<&[&str]>) {
    let registry = HostRegistry::new(|| false);
    let wait = Duration::from_secs(5);
    let result = Schema::new(Kind::ExactInteger, 64).unwrap();
    let spec = HostFunctionSpec::new(Declaration {
        capability: "test.read".into(),
        effect: Effect::Pure,
        thread: ThreadPolicy::Owner,
        minimum_arguments: 0,
        arguments: vec![],
        results: vec![result; arity],
        cost_units: 1,
        maximum_wait: wait,
    })
    .unwrap();
    let (tx, rx) = mpsc::channel();
    let closes = Arc::new(AtomicUsize::new(0));
    let retired = closes.clone();
    let function = registry
        .asynchronous(spec, move |call, _| {
            let retired = retired.clone();
            let pending = call.pending(
                wait,
                || panic!("contract error is a completed result"),
                move || {
                    retired.fetch_add(1, SeqCst);
                    Ok(())
                },
            )?;
            tx.send(pending.clone()).unwrap();
            Ok(RegisteredOutcome::Pending(pending))
        })
        .unwrap();
    let lib =
        NativeLibrary::new("test nullable", vec![1], [("read".into(), function)].into()).unwrap();
    let mut engine = Engine::new(EngineConfig {
        native_libraries: vec![lib],
        ..EngineConfig::default()
    });
    let id = HostIdentity::new(&engine, "test".into(), "try".into(), 1).unwrap();
    let authority = HostAuthority::new(
        id,
        "trace".into(),
        ["test.read".into()].into(),
        1,
        wait,
        Arc::new(Manual),
    )
    .unwrap();
    let fiber = engine
        .start("(import (except (rnrs) read) (test nullable)) (read)")
        .unwrap();
    let _binding = registry.bind(&fiber, authority).unwrap();
    while fiber.run_slice(256).unwrap() == FiberState::Ready {}
    assert_eq!(fiber.state(), FiberState::Waiting);
    let handle = rx.recv_timeout(wait).unwrap();
    assert!(handle.succeed_nullable(values).unwrap());
    match expect {
        None => assert_eq!(
            fiber.run_slice(256).unwrap_err().kind,
            ErrorKind::HostContract
        ),
        Some(expected) => {
            while fiber.run_slice(256).unwrap() == FiberState::Ready {}
            assert_eq!(fiber.result().unwrap().values, expected);
        }
    }
    assert_eq!(closes.load(SeqCst), 1);
    assert!(handle.is_retired());
    assert!(!handle.succeed_nullable(None).unwrap());
}
#[test]
fn null_container_or_element_fails_and_retires_once() {
    run(None, 1, None);
    run(Some(vec![None]), 1, None);
}
#[test]
fn present_results_preserve_value_arity_and_types() {
    run(Some(vec![]), 0, Some(&[]));
    run(
        Some(vec![
            Some(Datum::Number(Number::integer(7))),
            Some(Datum::Number(Number::integer(42))),
        ]),
        2,
        Some(&["7", "42"]),
    );
    run(
        Some(vec![Some(Datum::String("wrong type".into()))]),
        1,
        None,
    );
    run(Some(vec![]), 1, None);
}
