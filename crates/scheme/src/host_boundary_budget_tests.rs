use crate::{Datum, ErrorKind, Number, ResourceLimits, RunState, Vm, resources::ResourceBudget};
use alloc::{string::ToString, vec};
use num_bigint::BigInt;
use num_rational::BigRational;

fn datum(kind: usize) -> Datum {
    match kind {
        0 => Datum::Number(Number::Exact(BigRational::from_integer(
            BigInt::from(1u8) << 10000,
        ))),
        1 => Datum::String("x".repeat(8192)),
        2 => Datum::Symbol("x".repeat(8192)),
        3 => Datum::Bytevector(vec![1; 8192]),
        4 => Datum::Vector(vec![Datum::Boolean(true); 4096]),
        _ => Datum::list(vec![Datum::Boolean(true); 4096]),
    }
}
fn budget(vm: &mut Vm, allocation: u64, work: u64) {
    vm.attach_budget(Some(
        ResourceBudget::new(ResourceLimits {
            allocation_bytes: allocation,
            source_bytes: 0,
            snapshot_bytes: 0,
            work_units: work,
        })
        .unwrap(),
    ));
}
fn recover(vm: &mut Vm) {
    vm.cancel();
    assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
    assert_eq!(vm.eval("42").unwrap().values, ["42"]);
}

#[test]
fn active_host_exports_reserve_allocation_before_copying_each_owned_kind() {
    for kind in 0..6 {
        let mut vm = Vm::default();
        let value = vm.import_value(&datum(kind), true).unwrap();
        vm.start("42").unwrap();
        budget(&mut vm, 1024, 1_000_000);
        let error = vm.export_value(&value).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Resource, "kind {kind}");
        assert!(error.message.contains("Allocation"), "{error}");
        assert!(vm.resources().allocation_bytes <= 1024);
        recover(&mut vm);
    }
}

#[test]
fn active_host_exports_charge_work_for_every_owned_kind() {
    for kind in 0..6 {
        let mut vm = Vm::default();
        let value = vm.import_value(&datum(kind), true).unwrap();
        vm.start("42").unwrap();
        budget(&mut vm, 1 << 20, 64);
        let error = vm.export_value(&value).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Resource, "kind {kind}");
        assert!(error.message.contains("Work"), "{error}");
        assert!(vm.resources().work_units <= 64);
        recover(&mut vm);
    }
}

#[test]
fn active_export_cancellation_precedes_both_exhausted_domains() {
    let mut vm = Vm::default();
    let value = vm.import_value(&datum(0), true).unwrap();
    vm.start("42").unwrap();
    budget(&mut vm, 1, 1);
    vm.heap
        .budget
        .as_ref()
        .unwrap()
        .reserve(1, 0, 0, 1)
        .unwrap();
    let before = vm.resources();
    vm.cancellation.cancel();
    assert_eq!(
        vm.export_value(&value).unwrap_err().kind,
        ErrorKind::Cancelled
    );
    assert_eq!(vm.resources(), before);
    recover(&mut vm);
}

#[test]
fn repeated_exports_and_gc_share_the_active_allocation_ledger() {
    let mut vm = Vm::default();
    let value = vm.import_value(&datum(0), true).unwrap();
    vm.start("42").unwrap();
    budget(&mut vm, 8192, 1_000_000);
    let mut count = 0;
    loop {
        match vm.export_value(&value) {
            Ok(_) => count += 1,
            Err(error) => {
                assert_eq!(error.kind, ErrorKind::Resource);
                break;
            }
        }
        let used = vm.resources();
        vm.try_collect_garbage().unwrap();
        assert_eq!(vm.resources(), used);
        assert!(count < 8, "export copies bypassed the active ledger");
    }
    assert!(count > 0);
    recover(&mut vm);
}

#[test]
fn inactive_host_inspection_does_not_consume_a_finished_evaluation_budget() {
    let mut vm = Vm::default();
    let expected = datum(1);
    let value = vm.import_value(&expected, true).unwrap();
    budget(&mut vm, 1, 1);
    vm.cancellation.cancel();
    assert_eq!(vm.export_value(&value).unwrap(), expected);
    assert_eq!(vm.resources(), Default::default());
}

#[test]
fn host_exports_preserve_unicode_shared_data_and_cycle_rejection() {
    let mut vm = Vm::default();
    let data = Datum::Vector(vec![
        Datum::String("\u{1f600}\u{4e2d}".to_string()),
        Datum::Boolean(false),
    ]);
    let value = vm.import_value(&data, true).unwrap();
    vm.start("42").unwrap();
    assert_eq!(vm.export_value(&value).unwrap(), data);
    assert!(matches!(vm.run_slice(4096).unwrap(), RunState::Complete(_)));
    vm.set_vector_ref(&value, 1, &value).unwrap();
    vm.start("42").unwrap();
    assert_eq!(
        vm.export_value(&value).unwrap_err().kind,
        ErrorKind::Assertion
    );
    recover(&mut vm);
}

#[cfg(feature = "std")]
#[test]
fn deep_host_export_uses_a_small_native_stack() {
    let mut vm = Vm::default();
    let mut datum = Datum::Boolean(true);
    for _ in 0..128 {
        datum = Datum::Vector(vec![datum]);
    }
    let value = vm.import_value(&datum, true).unwrap();
    vm.start("42").unwrap();
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            assert_eq!(vm.export_value(&value).unwrap(), datum);
            assert!(matches!(vm.run_slice(4096).unwrap(), RunState::Complete(_)));
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn host_vector_setter_keeps_storage_aliases_and_heap_accounting() {
    let mut vm = Vm::default();
    let value = vm
        .import_value(&Datum::Vector(vec![Datum::Boolean(true); 65536]), true)
        .unwrap();
    let alias = value.clone();
    let replacement = vm.import_value(&Datum::Boolean(false), false).unwrap();
    let handle = vm.roots.get(&value).unwrap();
    let storage = match vm.heap.get(&handle).unwrap() {
        crate::heap::Object::Vector(values, _) => {
            (values.as_ptr(), values.len(), values.capacity())
        }
        _ => unreachable!(),
    };
    budget(&mut vm, 1, 1);
    let usage = vm.resources();
    let bytes = vm.heap.bytes;
    for _ in 0..32 {
        vm.set_vector_ref(&value, 65535, &replacement).unwrap();
    }
    assert_eq!(vm.resources(), usage);
    assert_eq!(vm.heap.bytes, bytes);
    match vm.heap.get(&handle).unwrap() {
        crate::heap::Object::Vector(values, _) => {
            assert_eq!(storage, (values.as_ptr(), values.len(), values.capacity()))
        }
        _ => unreachable!(),
    }
    let last = vm.vector_ref(&alias, 65535).unwrap();
    assert_eq!(vm.export_value(&last).unwrap(), Datum::Boolean(false));
}

#[test]
fn host_vector_setter_preserves_failure_priority_and_original_contents() {
    let mut vm = Vm::default();
    let value = vm
        .import_value(&Datum::Vector(vec![Datum::Boolean(true)]), true)
        .unwrap();
    let immutable = vm
        .import_value(&Datum::Vector(vec![Datum::Boolean(true)]), false)
        .unwrap();
    let replacement = vm.import_value(&Datum::Boolean(false), false).unwrap();
    assert_eq!(
        vm.set_vector_ref(&immutable, usize::MAX, &replacement)
            .unwrap_err()
            .kind,
        ErrorKind::Assertion
    );
    assert_eq!(
        vm.set_vector_ref(&value, usize::MAX, &replacement)
            .unwrap_err()
            .kind,
        ErrorKind::Range
    );
    assert_eq!(
        vm.set_vector_ref(&replacement, 0, &replacement)
            .unwrap_err()
            .kind,
        ErrorKind::Type
    );
    let mut other = Vm::default();
    let foreign = other.import_value(&Datum::Boolean(false), false).unwrap();
    assert_eq!(
        vm.set_vector_ref(&value, 0, &foreign).unwrap_err().kind,
        ErrorKind::State
    );
    let first = vm.vector_ref(&value, 0).unwrap();
    assert_eq!(vm.export_value(&first).unwrap(), Datum::Boolean(true));
}
