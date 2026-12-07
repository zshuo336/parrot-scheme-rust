use parrot_scheme_rust::host_contract::{
    Declaration, Effect, HostFunctionSpec, Kind, Schema, ThreadPolicy,
};
use parrot_scheme_rust::{Datum, NativeFunction, NativeLibrary, RunState, Vm};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

fn signature(arguments: Vec<Schema>) -> HostFunctionSpec {
    HostFunctionSpec::new(Declaration {
        capability: "device.read".into(),
        effect: Effect::DeviceRead,
        thread: ThreadPolicy::OwnerNonMain,
        minimum_arguments: arguments.len(),
        arguments,
        results: vec![Schema::new(Kind::ExactInteger, 64).unwrap()],
        cost_units: 1,
        maximum_wait: Duration::ZERO,
    })
    .unwrap()
}

fn machine(read: NativeFunction) -> Vm {
    let library = NativeLibrary::new(
        "host test",
        vec![1],
        BTreeMap::from([("read-value".into(), read)]),
    )
    .unwrap();
    let mut vm = Vm::default();
    vm.add_native_library(library).unwrap();
    vm
}

fn finish(vm: &mut Vm, expression: &str) -> parrot_scheme_rust::Result<Vec<String>> {
    vm.start_named(
        "registry.ss",
        &format!("(import (rnrs) (host test)) {expression}"),
    )?;
    for _ in 0..10_000 {
        match vm.run_slice(256)? {
            RunState::Complete(result) => return Ok(result.values),
            RunState::Yielded => (),
            #[cfg(feature = "std")]
            RunState::Waiting { .. } => panic!("synchronous call unexpectedly suspended"),
        }
    }
    panic!("synchronous call did not complete")
}

#[test]
fn invalid_arguments_preserve_budget_and_never_enter_body() {
    let remaining = Arc::new(AtomicUsize::new(10));
    let calls = Arc::new(AtomicUsize::new(0));
    let balance = remaining.clone();
    let count = calls.clone();
    let read = signature(vec![Schema::new(Kind::String, 3).unwrap()])
        .synchronous(
            move |declaration, _| {
                balance.fetch_sub(declaration.cost_units as usize, Ordering::SeqCst);
                Ok(())
            },
            move |cx, _| {
                count.fetch_add(1, Ordering::SeqCst);
                Ok(vec![cx.integer(1)?])
            },
        )
        .unwrap();
    let mut vm = machine(read);
    for expression in ["(read-value 42)", "(read-value \"four\")"] {
        let error = finish(&mut vm, expression).unwrap_err();
        assert_eq!(error.kind.code(), "host-contract");
        assert_eq!(remaining.load(Ordering::SeqCst), 10);
    }
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(finish(&mut vm, "(read-value \"三😀a\")").unwrap(), ["1"]);
    assert_eq!(remaining.load(Ordering::SeqCst), 9);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn synchronous_results_check_type_and_count() {
    for empty in [true, false] {
        let read = signature(vec![])
            .synchronous(
                |_, _| Ok(()),
                move |cx, _| {
                    if empty {
                        return Ok(vec![]);
                    }
                    Ok(vec![cx.import(&Datum::String("wrong".into()))?])
                },
            )
            .unwrap();
        let mut vm = machine(read);
        let error = finish(&mut vm, "(read-value)").unwrap_err();
        assert_eq!(error.kind.code(), "host-contract");
    }
}

#[test]
fn returned_invocation_finishes_with_its_value() {
    let read = signature(vec![])
        .synchronous(|_, _| Ok(()), |cx, _| Ok(vec![cx.integer(1)?]))
        .unwrap();
    assert_eq!(finish(&mut machine(read), "(read-value)").unwrap(), ["1"]);
}
