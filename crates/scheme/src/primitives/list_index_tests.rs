use crate::{ErrorKind, ResourceLimits, RunState, Vm, resources::ResourceBudget};

fn enter(vm: &mut Vm, name: &str, source: &str) {
    vm.start(source).unwrap();
    for _ in 0..256 {
        if vm
            .native_work
            .as_ref()
            .is_some_and(|work| work.name() == name)
        {
            return;
        }
        if !matches!(vm.run_slice(1).unwrap(), RunState::Yielded) {
            break;
        }
    }
    panic!("{name} completed without yielding the walk");
}

#[test]
fn list_index_slices_keep_the_remaining_tail_alive() {
    for (name, expected) in [("list-tail", "(target)"), ("list-ref", "target")] {
        let mut vm = Vm::default();
        // The argument list has no global root while the walk is suspended.
        let source = alloc::format!(
            "({name} (let loop ((n 129) (p '(target))) (if (= n 0) p (loop (- n 1) (cons n p)))) 129)"
        );
        vm.start(&source).unwrap();
        while vm.native_work.as_ref().is_none_or(|w| w.name() != name) {
            assert!(
                matches!(vm.run_slice(1).unwrap(), RunState::Yielded),
                "{name} completed without yielding the walk"
            );
        }
        for slice in 1..=3 {
            vm.try_collect_garbage().unwrap();
            let step = vm.run_slice(1).unwrap();
            assert_eq!(vm.native_work.is_some(), slice < 3);
            if let RunState::Complete(result) = step {
                assert_eq!(result.values, [expected]);
            }
        }
        while vm.is_running() {
            if let RunState::Complete(result) = vm.run_slice(8).unwrap() {
                assert_eq!(result.values, [expected]);
                break;
            }
        }
    }
}

#[test]
fn list_index_slices_keep_budget_and_handle_cancellation() {
    for name in ["list-tail", "list-ref"] {
        for cancel in [false, true] {
            let mut vm = Vm::default();
            vm.eval("(define source (list 1 2)) (define result 'original) (set-cdr! (cdr source) source)").unwrap();
            enter(
                &mut vm,
                name,
                &alloc::format!("(set! result ({name} source 200))"),
            );
            vm.attach_budget(Some(
                ResourceBudget::new(ResourceLimits {
                    work_units: 100,
                    ..ResourceLimits::default()
                })
                .unwrap(),
            ));
            assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
            assert!(vm.resources().work_units >= 64);
            if cancel {
                vm.cancel();
            }
            assert_eq!(
                vm.run_slice(1).unwrap_err().kind,
                if cancel {
                    ErrorKind::Cancelled
                } else {
                    ErrorKind::Resource
                }
            );
            vm.attach_budget(None);
            assert_eq!(
                vm.eval("(list result (list-ref source 201))")
                    .unwrap()
                    .values,
                ["(original 2)"]
            );
        }
    }
}

#[test]
fn list_index_preserves_inline_and_dotted_tail_semantics() {
    let mut vm = Vm::default();
    vm.eval("(define xs (let loop ((n 64) (p 'end)) (if (= n 0) p (loop (- n 1) (cons n p)))))")
        .unwrap();
    vm.start("(list (list-tail 'atom 0) (list-tail xs 64) (list-ref xs 63))")
        .unwrap();
    loop {
        assert!(vm.native_work.is_none());
        if let RunState::Complete(result) = vm.run_slice(1).unwrap() {
            assert_eq!(result.values, ["(atom end 64)"]);
            break;
        }
    }
    assert_eq!(
        vm.eval("(list-ref xs 64)").unwrap_err().kind,
        ErrorKind::Type
    );
    assert_eq!(
        vm.eval("(list-tail xs 65)").unwrap_err().kind,
        ErrorKind::Type
    );
}
