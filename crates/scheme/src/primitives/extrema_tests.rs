use crate::{ErrorKind, ResourceLimits, RunState, Vm, resources::ResourceBudget};
use alloc::{format, vec};

fn enter(vm: &mut Vm, name: &str, source: &str) {
    vm.start(source).unwrap();
    for _ in 0..16000 {
        if vm.native_work.as_ref().is_some_and(|w| w.name() == name) {
            return;
        }
        if !matches!(vm.run_slice(1).unwrap(), RunState::Yielded) {
            break;
        }
    }
    panic!("{name} completed before yielding the argument scan");
}

#[test]
fn selecting_a_single_exact_operand_does_not_allocate_its_payload_again() {
    use crate::Number;
    use num_bigint::BigInt;
    use num_rational::BigRational;
    let mut vm = Vm::default();
    let wide = vm
        .num(Number::Exact(BigRational::from_integer(
            BigInt::from(1) << 16384usize,
        )))
        .unwrap();
    for name in ["min", "max"] {
        let budget = ResourceBudget::new(ResourceLimits {
            allocation_bytes: 64,
            work_units: 16,
            source_bytes: 0,
            snapshot_bytes: 0,
        })
        .unwrap();
        vm.attach_budget(Some(budget.clone()));
        let super::Action::Return(values) = super::call(&mut vm, name, vec![wide.clone()]).unwrap()
        else {
            panic!("expected a value")
        };
        assert_eq!(values.as_slice(), core::slice::from_ref(&wide));
        assert_eq!(budget.usage().allocation_bytes, 0);
        vm.attach_budget(None);
    }
}

#[test]
fn wide_extrema_retains_computed_values_across_gc_in_both_phases() {
    for (name, expected) in [("min", "-17"), ("max", "385")] {
        let mut vm = Vm::default();
        let mut program = format!("({name} (+ -20 3)");
        for n in 1..=385 {
            program.push_str(&format!(" (+ {n} 0)"));
        }
        program.push(')');
        enter(&mut vm, name, &program);
        let mut slices = 0;
        loop {
            vm.try_collect_garbage().unwrap();
            match vm.run_slice(1).unwrap() {
                RunState::Yielded => {
                    slices += 1;
                    assert!(slices < 60);
                }
                RunState::Complete(out) => {
                    assert_eq!(out.values, [expected]);
                    break;
                }
                #[cfg(feature = "std")]
                RunState::Waiting { .. } => panic!("unexpected host wait"),
            }
        }
        assert!(slices >= 8, "{name} finished in {slices} slices");
    }
}

#[test]
fn cancel_validation_and_selection_then_reuse_vm() {
    for (name, steps) in [("min", 1), ("max", 8)] {
        let mut vm = Vm::default();
        vm.eval("(define selected 'old)").unwrap();
        let program = format!("(set! selected ({name}{}))", " 42".repeat(385));
        enter(&mut vm, name, &program);
        for _ in 0..steps {
            assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
        }
        vm.cancel();
        assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
        vm.try_collect_garbage().unwrap();
        assert_eq!(vm.eval("selected").unwrap().values, ["old"]);
        assert_eq!(vm.eval("(max 4 2)").unwrap().values, ["4"]);
    }
}

#[test]
fn extrema_checks_late_operands_after_nan_and_preserves_exactness() {
    let mut vm = Vm::default();
    for name in ["min", "max"] {
        let args = " 2".repeat(130);
        assert!(vm.eval(&format!("({name} +nan.0{args} #f)")).is_err());
        assert!(vm.eval(&format!("({name} +nan.0{args} 1+2i)")).is_err());
        assert_eq!(
            vm.eval(&format!("(nan? ({name} 2{args} +nan.0))"))
                .unwrap()
                .values,
            ["#t"]
        );
        assert_eq!(
            vm.eval(&format!("(exact? ({name} 1/3 {args} 2.0))"))
                .unwrap()
                .values,
            ["#f"]
        );
        assert_eq!(
            vm.eval(&format!("(exact? ({name} 1/3 {args}))"))
                .unwrap()
                .values,
            ["#t"]
        );
    }
}
