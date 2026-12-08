use crate::{ErrorKind, RunState, Vm};

fn suspend(vm: &mut Vm, source: &str, name: &str) {
    vm.start(source).unwrap();
    while vm
        .native_work
        .as_ref()
        .is_none_or(|walk| walk.name() != name)
    {
        assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
    }
}

#[test]
fn suspended_search_keeps_the_original_entry_and_comparison_alive() {
    for (name, source) in [
        (
            "member",
            "(let ((tail (list (make-vector 640 'key)))) (eq? tail (member (make-vector 640 'key) tail)))",
        ),
        (
            "assoc",
            "(let ((entry (cons (make-vector 640 'key) 42))) (eq? entry (assoc (make-vector 640 'key) (list entry))))",
        ),
        (
            "memv",
            "(let* ((key (string->symbol (make-string 8192 #\\a))) (tail (list (string->symbol (make-string 8192 #\\a))))) (eq? tail (memv key tail)))",
        ),
    ] {
        let mut vm = Vm::default();
        suspend(&mut vm, source, name);
        let mut collections = 0;
        loop {
            vm.try_collect_garbage().unwrap();
            collections += 1;
            if let RunState::Complete(result) = vm.run_slice(8).unwrap() {
                assert_eq!(result.values, ["#t"]);
                break;
            }
        }
        assert!(collections > 0);
    }
}

#[test]
fn cancel_list_search_and_reuse_the_same_vm() {
    let mut vm = Vm::default();
    vm.eval("(define xs (vector->list (make-vector 4096 '(other . 0))))")
        .unwrap();
    for name in ["memq", "memv", "member", "assq", "assv", "assoc"] {
        suspend(&mut vm, &alloc::format!("({name} 'missing xs)"), name);
        vm.cancellation.cancel();
        assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
        vm.set_cancellation(crate::Cancellation::default()).unwrap();
        assert_eq!(vm.eval("(assq 'other xs)").unwrap().values, ["(other . 0)"]);
    }
}
