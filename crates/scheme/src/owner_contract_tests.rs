use crate::resources::ResourceBudget;
use crate::{
    Cancellation, Datum, Engine, EngineConfig, ErrorKind, HostIo, HostIoResult, HostStream,
    NativeFunction, NativeLibrary, ResourceLimits, Vm,
};
use alloc::{collections::BTreeMap, sync::Arc, vec, vec::Vec};
use core::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

#[test]
fn nested_vm_owners_isolate_cancellation_budget_and_callback_threads() {
    let mut outer = Vm::default();
    let outer_budget = ResourceBudget::new(ResourceLimits::default()).unwrap();
    outer.attach_budget(Some(outer_budget.clone()));
    outer.charge_work(1).unwrap();
    let cancelled = Cancellation::default();
    {
        let mut inner = Vm::default();
        inner.cancellation = cancelled.clone();
        cancelled.cancel();
        assert_eq!(inner.charge_work(1).unwrap_err().kind, ErrorKind::Cancelled);
        assert!(outer.charge_work(0).is_ok());
        std::thread::spawn(|| {
            let independent = Vm::default();
            independent.charge_work(u64::MAX).unwrap();
            assert_eq!(independent.resources().work_units, 0);
        })
        .join()
        .unwrap();
    }
    assert!(cancelled.is_cancelled());
    outer.charge_work(7).unwrap();
    assert_eq!(outer_budget.usage().work_units, 8);
    outer.cancellation.cancel();
    assert_eq!(outer.charge_work(0).unwrap_err().kind, ErrorKind::Cancelled);
    assert!(Vm::default().charge_work(0).is_ok());
}

struct Cleanup {
    flushes: Arc<AtomicUsize>,
    bytes: Mutex<Vec<u8>>,
}
impl HostIo for Cleanup {
    fn read(&self, _: &mut [u8]) -> HostIoResult<usize> {
        Ok(0)
    }
    fn write(&self, _: HostStream, bytes: &[u8]) -> HostIoResult<()> {
        self.bytes.lock().unwrap().extend_from_slice(bytes);
        Ok(())
    }
    fn channel_identity(&self, _: HostStream) -> u64 {
        1
    }
    fn flush(&self, _: HostStream) -> HostIoResult<()> {
        let mut independent = Vm::default();
        let value = independent
            .import_value(&Datum::list(vec![Datum::Boolean(true); 1000]), true)
            .unwrap();
        let data = independent.roots.get(&value).unwrap();
        assert_eq!(independent.elements(&data).unwrap().len(), 1000);
        self.flushes.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

#[test]
fn primitive_cancellation_propagates_through_runtime_macro_and_eval_and_retires_cleanly() {
    for source in [
        "(import (rnrs) (probe bits)) (guard (c (else (display 'caught))) (bitwise-reverse-bit-field (load-bits) 0 65536)) (display 'unexpected)",
        "(import (for (rnrs) run expand) (for (probe bits) run expand)) (define-syntax m (lambda (s) (bitwise-reverse-bit-field (load-bits) 0 65536) #'42)) (m)",
        "(import (rnrs) (rnrs eval) (probe bits)) (eval '(bitwise-reverse-bit-field (load-bits) 0 65536) (environment '(rnrs) '(probe bits)))",
    ] {
        let (token, polls) = Cancellation::after_polls(40);
        let load = NativeFunction::new(0, 0, move |context, _| {
            let value = context.integer(3)?;
            context.vm.cancellation = token.clone();
            Ok(vec![value])
        })
        .unwrap();
        let library = NativeLibrary::new(
            "probe bits",
            vec![1],
            BTreeMap::from([("load-bits".into(), load)]),
        )
        .unwrap();
        let flushes = Arc::new(AtomicUsize::new(0));
        let io = Arc::new(Cleanup {
            flushes: flushes.clone(),
            bytes: Mutex::default(),
        });
        let mut engine = Engine::new(EngineConfig {
            native_libraries: vec![library],
            host_io: Some(io.clone()),
            ..Default::default()
        });
        let error = engine
            .evaluate_named("primitive-cancel.ss", source)
            .unwrap_err();
        assert_eq!(error.kind, ErrorKind::Cancelled, "{error}");
        assert_eq!(error.span.as_ref().unwrap().name, "primitive-cancel.ss");
        assert_eq!(polls.0.load(Ordering::SeqCst), 40);
        assert!(io.bytes.lock().unwrap().is_empty());
        if !source.contains("define-syntax") {
            assert_eq!(flushes.load(Ordering::SeqCst), 1, "{source}");
        } else {
            assert!(flushes.load(Ordering::SeqCst) > 0);
        }
        assert_eq!(engine.evaluate("42").unwrap().values, ["42"]);
        assert!(Vm::default().charge_work(0).is_ok());
    }
}

#[test]
fn syntax_decomposition_cancels_inside_traversal() {
    let mut vm = Vm::default();
    let one = vm.num(crate::Number::integer(1)).unwrap();
    let datum = vm
        .list(&vec![one; 10000], crate::heap::Value::Nil, false)
        .unwrap();
    let (token, polls) = Cancellation::after_polls(11);
    vm.cancellation = token;
    let error = crate::syntax::call(&mut vm, "syntax->datum", vec![datum])
        .err()
        .unwrap();
    assert_eq!(error.kind, ErrorKind::Cancelled);
    assert_eq!(polls.0.load(Ordering::SeqCst), 11);
}

#[test]
fn macro_and_runtime_keep_the_identical_explicit_ledger() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let captured = observed.clone();
    let observe = NativeFunction::new(0, 0, move |context, _| {
        captured
            .lock()
            .unwrap()
            .push(context.vm.heap.budget.clone().unwrap());
        Ok(vec![context.integer(42)?])
    })
    .unwrap();
    let library = NativeLibrary::new(
        "resource probe",
        vec![1],
        BTreeMap::from([("observe".into(), observe)]),
    )
    .unwrap();
    let mut engine = Engine::new(EngineConfig {
        native_libraries: vec![library],
        ..Default::default()
    });
    assert_eq!(engine.evaluate("(import (for (rnrs) run expand) (for (resource probe) run expand)) (define-syntax m (lambda (s) (observe) #'(observe))) (m)").unwrap().values, ["42"]);
    let observed = observed.lock().unwrap();
    assert_eq!(observed.len(), 2);
    assert!(observed[0].same_ledger(&observed[1]));
}

#[test]
fn owned_command_line_is_frozen_before_compilation() {
    let source = "(import (rnrs)) (command-line)";
    let mut arguments = vec!["original".into()];
    let mut vm = Vm::default();
    vm.set_command_line(arguments.clone()).unwrap();
    arguments[0] = "changed".into();
    assert_eq!(vm.eval(source).unwrap().values, ["(\"original\")"]);
    assert_eq!(arguments, ["changed"]);
}
