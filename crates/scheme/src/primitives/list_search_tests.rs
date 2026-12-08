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

#[test]
fn list_search_shares_its_slice_with_nested_comparisons() {
    extern crate std;
    let mut peaks = [0; 2];
    for (index, kind) in ["member", "assoc"].into_iter().enumerate() {
        let mut vm = Vm::default();
        vm.eval("(define key (make-bytevector 48 11))
                 (define candidate (make-bytevector 48 11))
                 (define tail (list key))
                 (define entry (cons key 42))
                 (define xs (append (vector->list (make-vector 150 candidate)) tail))
                 (define alist (append (vector->list (make-vector 150 (cons candidate 0))) (list entry)))
                 (bytevector-u8-set! candidate 47 12)").unwrap();
        let source = match kind {
            "member" => "(eq? tail (member key xs))",
            _ => "(eq? entry (assoc key alist))",
        };
        vm.attach_budget(Some(
            crate::resources::ResourceBudget::new(crate::ResourceLimits::default()).unwrap(),
        ));
        vm.start(source).unwrap();
        let mut peak = 0;
        let mut native_slices = 0;
        while vm.is_running() {
            let active = vm.native_work.as_ref().is_some_and(|w| w.name() == kind);
            let before = vm.resources().work_units;
            let step = vm.run_slice(1).unwrap();
            if active || vm.native_work.as_ref().is_some_and(|w| w.name() == kind) {
                peak = peak.max(vm.resources().work_units - before);
                native_slices += 1;
            }
            if let RunState::Complete(result) = step {
                assert_eq!(result.values, ["#t"]);
                break;
            }
        }
        assert!(native_slices > 1);
        std::println!("{kind} max_work={peak} slices={native_slices}");
        peaks[index] = peak;
    }
    // This fixture compares fixed-size bytes. Each scheduler step advances at most
    // 64 list or comparison positions, plus bookkeeping charged by the VM.
    assert!(
        peaks.into_iter().all(|work| work <= 256),
        "single-slice work: {peaks:?}"
    );
}
