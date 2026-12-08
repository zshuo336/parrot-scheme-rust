#![cfg(feature = "std")]

use parrot_scheme_rust::{
    Datum, Engine, EngineConfig, ExecutionIdentity, Fiber, FiberState, HostOutcome, NativeFunction,
    NativeLibrary, Number, Vm,
};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const PROGRAM: &str = "(import (rnrs) (host identity)) (capture)";

fn library(function: NativeFunction) -> NativeLibrary {
    NativeLibrary::new(
        "host identity",
        vec![1],
        BTreeMap::from([("capture".into(), function)]),
    )
    .unwrap()
}

fn recording(seen: Arc<Mutex<Vec<ExecutionIdentity>>>) -> NativeLibrary {
    library(
        NativeFunction::new(0, 0, move |cx, _| {
            seen.lock().unwrap().push(cx.execution_identity());
            Ok(vec![cx.integer(42)?])
        })
        .unwrap(),
    )
}

fn finish(fiber: &Fiber) {
    for _ in 0..1000 {
        match fiber.run_slice(256).unwrap() {
            FiberState::Ready => (),
            FiberState::Succeeded => {
                assert_eq!(fiber.result().unwrap().values, ["42"]);
                return;
            }
            other => panic!("unexpected state {other:?}"),
        }
    }
    panic!("execution did not finish")
}

#[test]
fn registration_and_callback_observe_the_same_fiber() {
    let seen = Arc::new(Mutex::new(vec![]));
    let config = EngineConfig {
        native_libraries: vec![recording(seen.clone())],
        ..Default::default()
    };
    let mut first = Engine::new(config.clone());
    let mut second = Engine::new(config);
    let fibers = [
        first.start(PROGRAM).unwrap(),
        first.start(PROGRAM).unwrap(),
        second.start(PROGRAM).unwrap(),
    ];
    let ids = fibers.each_ref().map(|f| f.execution_identity().unwrap());
    assert!(first.owns_execution(&ids[0]));
    assert!(!first.owns_execution(&ids[2]));
    assert!(ids[0].same_engine(&ids[1]));
    assert!(!ids[0].same_fiber(&ids[1]));
    assert!(!ids[0].same_generation(&ids[1]));
    assert!(!ids[0].same_engine(&ids[2]));
    for f in fibers {
        finish(&f);
    }
    assert_eq!(seen.lock().unwrap().as_slice(), ids.as_slice());
}

#[test]
fn repeated_vm_runs_preserve_fiber_and_replace_generation() {
    let seen = Arc::new(Mutex::new(vec![]));
    let mut vm = Vm::default();
    vm.add_native_library(recording(seen.clone())).unwrap();
    for _ in 0..2 {
        assert_eq!(vm.eval(PROGRAM).unwrap().values, ["42"]);
        assert_eq!(seen.lock().unwrap().last(), Some(&vm.execution_identity()));
    }
    let captures = seen.lock().unwrap();
    assert!(captures[0].same_engine(&captures[1]));
    assert!(captures[0].same_fiber(&captures[1]));
    assert!(!captures[0].same_generation(&captures[1]));
    assert_ne!(captures[0], captures[1]);
}

#[test]
fn worker_token_and_owner_share_the_registered_identity() {
    let captured = Arc::new(Mutex::new(None));
    let callback = captured.clone();
    let function = NativeFunction::asynchronous(0, 0, move |cx, _| {
        *callback.lock().unwrap() = Some(cx.execution_identity());
        Ok(HostOutcome::Pending(cx.pending(
            Duration::from_secs(10),
            || Ok(()),
            || Ok(()),
        )?))
    })
    .unwrap();
    let mut engine = Engine::new(EngineConfig {
        native_libraries: vec![library(function)],
        ..Default::default()
    });
    let fiber = engine.start(PROGRAM).unwrap();
    let owner = fiber.execution_identity().unwrap();
    for _ in 0..1000 {
        if fiber.run_slice(256).unwrap() == FiberState::Waiting {
            break;
        }
    }
    assert_eq!(fiber.state(), FiberState::Waiting);
    let token = fiber.pending_operation().unwrap();
    let callback = captured.lock().unwrap().take().unwrap();
    assert_eq!(owner, callback);
    let published = std::thread::spawn(move || {
        assert_eq!(token.execution_identity(), callback);
        token
            .succeed(vec![Datum::Number(Number::integer(42))])
            .unwrap()
    })
    .join()
    .unwrap();
    assert!(published);
    finish(&fiber);
    assert_eq!(fiber.execution_identity().unwrap(), owner);
}

#[test]
fn retired_token_keeps_its_generation_across_new_submissions() {
    let captured = Arc::new(Mutex::new(None));
    let callback = captured.clone();
    let function = NativeFunction::asynchronous(0, 0, move |cx, _| {
        let token = cx.pending(Duration::from_secs(10), || Ok(()), || Ok(()))?;
        assert!(token.succeed(vec![Datum::Number(Number::integer(42))])?);
        *callback.lock().unwrap() = Some(token.clone());
        Ok(HostOutcome::Pending(token))
    })
    .unwrap();
    let mut vm = Vm::default();
    vm.add_native_library(library(function)).unwrap();
    assert_eq!(vm.eval(PROGRAM).unwrap().values, ["42"]);
    let first = captured.lock().unwrap().take().unwrap();
    assert!(first.is_retired());
    let proc = vm.eval("(lambda () 42)").unwrap().objects[0].clone();
    assert!(
        !first
            .execution_identity()
            .same_generation(&vm.execution_identity())
    );
    let previous = vm.execution_identity();
    assert_eq!(vm.call_value(&proc, &[]).unwrap().values, ["42"]);
    assert!(!previous.same_generation(&vm.execution_identity()));
    assert!(
        first
            .execution_identity()
            .same_fiber(&vm.execution_identity())
    );
    assert!(!first.succeed(vec![]).unwrap());
}
