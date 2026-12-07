use crate::{ErrorKind, RunState, Vm};

fn copying(vm: &Vm) -> bool {
    vm.native_work
        .as_ref()
        .is_some_and(|work| work.name() == "bytevector-copy")
}

fn reach_copy(vm: &mut Vm, source: &str) {
    vm.start(source).unwrap();
    for _ in 0..120 {
        if copying(vm) {
            return;
        }
        assert!(
            matches!(vm.run_slice(1).unwrap(), RunState::Yielded),
            "large copy completed without yielding"
        );
    }
    panic!("large copy did not reach a scheduling point");
}

#[test]
fn large_copy_yields_each_block_and_preserves_unbound_source_across_gc() {
    let mut vm = Vm::default();
    reach_copy(
        &mut vm,
        "(let ((c (bytevector-copy (make-bytevector 769 21)))) (list (bytevector-length c) (bytevector-u8-ref c 768)))",
    );
    for _ in 0..3 {
        assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
        assert!(copying(&vm));
        vm.try_collect_garbage().unwrap();
    }
    loop {
        if let RunState::Complete(result) = vm.run_slice(10).unwrap() {
            assert_eq!(result.values, ["(769 21)"]);
            break;
        }
    }
}

#[test]
fn cancel_retires_partial_copy_and_leaves_bindings_intact() {
    let mut vm = Vm::default();
    vm.eval("(define src (make-bytevector 513 9)) (define dst 'old)")
        .unwrap();
    reach_copy(&mut vm, "(set! dst (bytevector-copy src))");
    assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
    vm.cancel();
    assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
    assert!(!copying(&vm));
    vm.try_collect_garbage().unwrap();
    assert_eq!(
        vm.eval("(list dst (bytevector-u8-ref src 512))")
            .unwrap()
            .values,
        ["(old 9)"]
    );
    assert_eq!(vm.eval("(set! dst (bytevector-copy src)) (bytevector-u8-set! dst 512 17) (list (bytevector-u8-ref src 512) (bytevector-u8-ref dst 512))").unwrap().values, ["(9 17)"]);
}

#[test]
fn empty_and_single_block_copies_remain_inline() {
    let mut vm = Vm::default();
    for n in [0, 1, 255, 256] {
        vm.start(&alloc::format!(
            "(bytevector-length (bytevector-copy (make-bytevector {n} 17)))"
        ))
        .unwrap();
        loop {
            assert!(!copying(&vm));
            if let RunState::Complete(out) = vm.run_slice(1).unwrap() {
                assert_eq!(out.values, [alloc::format!("{n}")]);
                break;
            }
        }
    }
}
