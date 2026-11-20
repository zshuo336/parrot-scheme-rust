use parrot_scheme_rust::{
    Cancellation, Datum, Error, ErrorKind, NativeFunction, NativeLibrary, Vm,
};
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

fn library(functions: impl IntoIterator<Item = (&'static str, NativeFunction)>) -> NativeLibrary {
    NativeLibrary::new(
        "parrot test",
        vec![1],
        functions.into_iter().map(|(k, v)| (k.into(), v)).collect(),
    )
    .unwrap()
}
fn constant(value: i64) -> NativeFunction {
    NativeFunction::new(0, 0, move |context, _| Ok(vec![context.integer(value)?])).unwrap()
}
fn engine(library: NativeLibrary) -> Vm {
    let mut vm = Vm::default();
    vm.add_native_library(library).unwrap();
    vm
}
#[test]
fn imports_versions_aliases() {
    let mut vm = engine(library([("answer", constant(42))]));
    vm.add_library_source("(library (relay) (export answer) (import (parrot test (1))))")
        .unwrap();
    assert_eq!(vm.eval("(import (rnrs) (relay) (prefix (parrot test ((>= 1))) h:)) (list (answer) (eq? answer h:answer))").unwrap().values, ["(42 #t)"]);
    assert_eq!(
        vm.eval("(import (parrot test (2))) (answer)")
            .unwrap_err()
            .kind,
        ErrorKind::Library
    );
    assert_eq!(
        vm.eval("(import (rnrs) (parrot test)) (set! answer 3)")
            .unwrap_err()
            .kind,
        ErrorKind::Compile
    );
}
#[test]
fn explicit_namespace() {
    let mut vm = engine(library([("answer", constant(42))]));
    for source in [
        "(import (rnrs)) (answer)",
        "(answer)",
        "(import (rnrs)) (%native:parrot:test:answer)",
        "(\\x0;native:0)",
    ] {
        vm.eval(source).unwrap_err();
    }
    Vm::default()
        .eval("(import (parrot test)) (answer)")
        .unwrap_err();
}
#[test]
fn dynamic_eval() {
    let mut vm = engine(library([("answer", constant(42))]));
    vm.add_library_source("(library (relay) (export value) (import (rnrs base) (parrot test)) (define value (answer)))").unwrap();
    assert_eq!(
        vm.eval("(import (rnrs) (rnrs eval)) (eval 'value (environment '(relay)))")
            .unwrap()
            .values,
        ["42"]
    );
}
#[test]
fn snapshots_multiple_values() {
    let mut vm = engine(library([
        (
            "pair",
            NativeFunction::new(2, 2, |_, arguments| Ok(arguments.to_vec())).unwrap(),
        ),
        (
            "none",
            NativeFunction::new(0, 0, |_, _| Ok(vec![])).unwrap(),
        ),
    ]));
    assert_eq!(
        vm.eval("(import (rnrs) (parrot test)) (call-with-values (lambda () (pair 2 3)) list)")
            .unwrap()
            .values,
        ["(2 3)"]
    );
    assert_eq!(
        vm.eval("(import (rnrs) (parrot test)) (call-with-values none list)")
            .unwrap()
            .values,
        ["()"]
    );
    assert_eq!(vm.eval("(import (rnrs) (parrot test)) (let ((p (list 1))) (call-with-values (lambda () (pair p p)) (lambda (a b) (and (eq? p a) (eq? a b)))))").unwrap().values, ["#t"]);
}
#[test]
fn wrong_arity_has_no_effect() {
    let calls = Arc::new(AtomicUsize::new(0));
    let next = calls.clone();
    let mut vm = engine(library([(
        "next",
        NativeFunction::new(0, 0, move |context, _| {
            next.fetch_add(1, Ordering::SeqCst);
            Ok(vec![context.import(&Datum::Boolean(true))?])
        })
        .unwrap(),
    )]));
    let failure = vm
        .eval_named("arity.ss", "(import (parrot test)) (next 1)")
        .unwrap_err();
    assert_eq!(failure.kind, ErrorKind::Arity);
    assert_eq!(failure.span.unwrap().source.unwrap().name, "arity.ss");
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}
#[test]
fn host_errors_are_private() {
    let mut vm = engine(library([(
        "fail",
        NativeFunction::new(0, 0, |_, _| {
            Err(Error::host(std::io::Error::other(
                "private credential value",
            )))
        })
        .unwrap(),
    )]));
    let failure = vm.eval("(import (parrot test)) (fail)").unwrap_err();
    assert_eq!(failure.kind, ErrorKind::Host);
    assert!(
        failure
            .cause
            .as_ref()
            .unwrap()
            .downcast_ref::<std::io::Error>()
            .is_some()
    );
    assert!(!failure.message.contains("credential"));
    let result=vm.eval("(import (rnrs) (parrot test)) (guard (e ((assertion-violation? e) (condition-message e))) (fail))").unwrap();
    assert!(result.values[0].contains("parrot test/fail"));
    assert!(!result.values[0].contains("credential"));
}
#[test]
fn invalid_result_count() {
    let mut vm = engine(library([(
        "bad",
        NativeFunction::new(0, 0, |context, _| {
            Ok(vec![context.import(&Datum::Boolean(true))?; 4097])
        })
        .unwrap(),
    )]));
    assert_eq!(
        vm.eval("(import (parrot test)) (bad)").unwrap_err().kind,
        ErrorKind::Host
    );
}
#[test]
fn cancellation_at_boundaries() {
    let token = Cancellation::default();
    let calls = Arc::new(AtomicUsize::new(0));
    let next = calls.clone();
    let mut vm = engine(library([(
        "cancel",
        NativeFunction::new(0, 0, move |context, _| {
            next.fetch_add(1, Ordering::SeqCst);
            context.cancellation().cancel();
            Ok(vec![context.import(&Datum::Boolean(true))?])
        })
        .unwrap(),
    )]));
    vm.set_cancellation(token).unwrap();
    let source = "(import (rnrs) (parrot test)) (guard (e (else 'caught)) (cancel))";
    assert_eq!(vm.eval(source).unwrap_err().kind, ErrorKind::Cancelled);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(vm.eval(source).unwrap_err().kind, ErrorKind::Cancelled);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[cfg(feature = "std")]
#[test]
fn interrupted_native_callbacks_cancel_evaluation_and_preserve_thread_signal() {
    let mut vm = engine(library([(
        "stop",
        NativeFunction::new(0, 0, |_, _| {
            Err(Error::host(std::io::Error::from(
                std::io::ErrorKind::Interrupted,
            )))
        })
        .unwrap(),
    )]));
    let cancellation = Cancellation::default();
    vm.set_cancellation(cancellation.clone()).unwrap();
    let interrupt = parrot_scheme_rust::ThreadInterrupt::current();
    interrupt.take();
    let failure = vm.eval("(import (parrot test)) (stop)").unwrap_err();
    let signalled = interrupt.take();
    assert_eq!(failure.kind, ErrorKind::Cancelled);
    assert!(cancellation.is_cancelled());
    assert!(signalled);
    assert!(!interrupt.is_interrupted());
}
#[cfg(feature = "std")]
#[test]
fn recursive_host_entry() {
    let mut vm = engine(library([(
        "nested",
        NativeFunction::new(0, 0, |_, _| {
            let _ = Vm::new(Default::default())?;
            Ok(vec![])
        })
        .unwrap(),
    )]));
    let failure = vm.eval("(import (parrot test)) (nested)").unwrap_err();
    assert_eq!(failure.kind, ErrorKind::Host);
    assert_eq!(
        failure
            .cause
            .as_ref()
            .unwrap()
            .downcast_ref::<Error>()
            .unwrap()
            .kind,
        ErrorKind::State
    );
    assert_eq!(Vm::default().eval("42").unwrap().values, ["42"]);
}
#[test]
fn registration_snapshots() {
    let mut exports = BTreeMap::from([("answer".into(), constant(42))]);
    let lib = NativeLibrary::new("parrot test", vec![1], exports.clone()).unwrap();
    exports.insert("answer".into(), constant(99));
    exports.insert("extra".into(), constant(1));
    let mut vm = engine(lib.clone());
    assert_eq!(
        vm.eval("(import (parrot test)) (answer)").unwrap().values,
        ["42"]
    );
    vm.eval("(import (parrot test)) (extra)").unwrap_err();
    vm.add_native_library(lib).err().unwrap();
    assert_eq!(
        vm.eval("(library (parrot test) (export) (import (rnrs))) (import (parrot test))")
            .unwrap_err()
            .kind,
        ErrorKind::Library
    );
    assert!(
        NativeLibrary::new(
            "rnrs base",
            vec![1],
            BTreeMap::from([("x".into(), constant(1))])
        )
        .is_err()
    );
    for name in ["x) (evil", "%private"] {
        assert!(
            NativeLibrary::new(
                "parrot test",
                vec![1],
                BTreeMap::from([(name.into(), constant(1))])
            )
            .is_err()
        );
    }
    assert!(NativeFunction::new(2, 1, |_, _| Ok(vec![])).is_err());
    assert!(
        NativeLibrary::new(
            "parrot test",
            vec![-1],
            BTreeMap::from([("x".into(), constant(1))])
        )
        .is_err()
    );
}
#[test]
fn expansion_uses_native_bindings() {
    let mut vm = engine(library([("answer", constant(42))]));
    assert_eq!(vm.eval("(import (rnrs) (for (parrot test) expand)) (define-syntax result (lambda (stx) (datum->syntax #'result (answer)))) (result)").unwrap().values,["42"]);
}
