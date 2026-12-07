use crate::{
    Error, ErrorKind, LibrarySet, Limits, NativeExecutionDomain, NativeFunction, NativeLibrary,
    RunState, Vm,
};
use alloc::{collections::BTreeMap, sync::Arc, vec};
use spin::Mutex;

fn vm(domain: &NativeExecutionDomain) -> Vm {
    Vm::with_native_domain(Limits::default(), LibrarySet::default(), domain.clone()).unwrap()
}

fn finish(vm: &mut Vm) {
    loop {
        match vm.run_slice(4096).unwrap() {
            RunState::Complete(result) => {
                assert_eq!(result.values, ["42"]);
                assert_eq!(result.output, "inner");
                return;
            }
            RunState::Yielded => {}
            #[cfg(feature = "std")]
            RunState::Waiting { .. } => panic!("No asynchronous operation expected"),
        }
    }
}

fn check_callback(source: &str) {
    let domain = NativeExecutionDomain::new();
    let mut inner = vm(&domain);
    inner.start("(begin (display \"inner\") 42)").unwrap();
    let inner = Arc::new(Mutex::new(inner));
    let observed = Arc::new(Mutex::new(0));
    let target = inner.clone();
    let observations = observed.clone();
    let shared = domain.clone();
    let function = NativeFunction::new(0, 0, move |context, _| {
        let mut target = target.lock();
        let before = target.statistics().instructions;
        assert_eq!(target.run_slice(4096).unwrap_err().kind, ErrorKind::State);
        assert_eq!(target.run_slice(0).unwrap_err().kind, ErrorKind::State);
        assert_eq!(
            target.inspect_input("blocked.ss", "42").unwrap_err().kind,
            ErrorKind::State
        );
        assert!(matches!(
            Vm::with_native_domain(Limits::default(), LibrarySet::default(), shared.clone()),
            Err(error) if error.kind == ErrorKind::State
        ));
        assert_eq!(target.statistics().instructions, before);
        assert!(target.is_running());
        assert!(target.captured_output().is_empty());
        *observations.lock() += 1;
        Ok(vec![context.integer(7)?])
    })
    .unwrap();
    let mut outer = vm(&domain);
    outer
        .add_native_library(
            NativeLibrary::new(
                "host domain",
                vec![1],
                BTreeMap::from([("probe".into(), function)]),
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(outer.eval(source).unwrap().values, ["7"]);
    assert_eq!(*observed.lock(), 1);
    finish(&mut inner.lock());
    assert_eq!(outer.eval("42").unwrap().values, ["42"]);
    assert_eq!(vm(&domain).eval("42").unwrap().values, ["42"]);
}

#[test]
fn runtime_callback_excludes_shared_vm_and_constructor() {
    check_callback("(import (host domain)) (probe)");
}

#[test]
fn transformer_vm_inherits_native_domain() {
    check_callback(
        "(import (rnrs) (for (host domain) expand)) \
        (define-syntax answer (lambda (stx) (datum->syntax #'answer (probe)))) (answer)",
    );
}

#[test]
fn dynamic_eval_transformer_inherits_native_domain() {
    check_callback(
        "(import (rnrs) (rnrs eval)) \
        (eval '(let-syntax ((answer (lambda (stx) (datum->syntax #'answer (probe))))) (answer)) \
        (environment '(rnrs) '(for (host domain) expand)))",
    );
}

#[test]
fn ordinary_callback_error_releases_domain() {
    let domain = NativeExecutionDomain::new();
    let mut outer = vm(&domain);
    outer
        .add_native_library(
            NativeLibrary::new(
                "host domain",
                vec![1],
                BTreeMap::from([(
                    "fail".into(),
                    NativeFunction::new(0, 0, |_, _| {
                        Err(Error::new(ErrorKind::Assertion, "failure"))
                    })
                    .unwrap(),
                )]),
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(
        outer
            .eval("(import (host domain)) (fail)")
            .unwrap_err()
            .kind,
        ErrorKind::Assertion
    );
    assert_eq!(outer.eval("42").unwrap().values, ["42"]);
    assert_eq!(vm(&domain).eval("42").unwrap().values, ["42"]);
}

#[test]
fn cancelled_callback_releases_domain() {
    let domain = NativeExecutionDomain::new();
    let mut outer = vm(&domain);
    outer
        .add_native_library(
            NativeLibrary::new(
                "host domain",
                vec![1],
                BTreeMap::from([(
                    "cancel".into(),
                    NativeFunction::new(0, 0, |context, _| {
                        context.cancellation().cancel();
                        Ok(vec![])
                    })
                    .unwrap(),
                )]),
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(
        outer
            .eval("(import (host domain)) (cancel)")
            .unwrap_err()
            .kind,
        ErrorKind::Cancelled
    );
    assert_eq!(vm(&domain).eval("42").unwrap().values, ["42"]);
    assert_eq!(outer.eval("42").unwrap().values, ["42"]);
}

#[test]
fn separate_domains_do_not_share_active_state() {
    let domain = NativeExecutionDomain::new();
    let independent = NativeExecutionDomain::new();
    let boundary = crate::native::Boundary::enter_in(Some(&domain)).unwrap();
    assert_eq!(domain.check_entry().unwrap_err().kind, ErrorKind::State);
    independent.check_entry().unwrap();
    drop(boundary);
    domain.check_entry().unwrap();
}

#[cfg(feature = "std")]
#[test]
fn independent_thread_and_domain_can_execute_during_callback() {
    let domain = NativeExecutionDomain::new();
    let mut outer = vm(&domain);
    outer
        .add_native_library(
            NativeLibrary::new(
                "host domain",
                vec![1],
                BTreeMap::from([(
                    "probe".into(),
                    NativeFunction::new(0, 0, |context, _| {
                        let values = std::thread::spawn(|| {
                            vm(&NativeExecutionDomain::new()).eval("42").unwrap().values
                        })
                        .join()
                        .unwrap();
                        assert_eq!(values, ["42"]);
                        Ok(vec![context.integer(42)?])
                    })
                    .unwrap(),
                )]),
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(
        outer.eval("(import (host domain)) (probe)").unwrap().values,
        ["42"]
    );
}

#[cfg(feature = "std")]
#[test]
fn panicking_callback_releases_domain() {
    let domain = NativeExecutionDomain::new();
    let mut outer = vm(&domain);
    outer
        .add_native_library(
            NativeLibrary::new(
                "host domain",
                vec![1],
                BTreeMap::from([(
                    "fail".into(),
                    NativeFunction::new(0, 0, |_, _| panic!("native probe panic")).unwrap(),
                )]),
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(
        outer
            .eval("(import (host domain)) (fail)")
            .unwrap_err()
            .kind,
        ErrorKind::Fatal
    );
    assert_eq!(vm(&domain).eval("42").unwrap().values, ["42"]);
}
