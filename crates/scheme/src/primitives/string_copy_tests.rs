use crate::{ErrorKind, RunState, Vm};

fn reaches(vm: &mut Vm, source: &str, primitive: &str) {
    vm.start(source).unwrap();
    for _ in 0..180 {
        if vm
            .native_work
            .as_ref()
            .is_some_and(|work| work.name() == primitive)
        {
            return;
        }
        assert!(
            matches!(vm.run_slice(1).unwrap(), RunState::Yielded),
            "{primitive} finished without a copy boundary"
        );
    }
    panic!("{primitive} did not expose a copy boundary");
}

#[test]
fn copies_yield_with_live_source_and_keep_scalar_offsets() {
    for (primitive, expr) in [
        ("string-copy", "(string-copy (make-string 769 #\\x1f642))"),
        ("substring", "(substring (make-string 779 #\\x1f642) 5 774)"),
    ] {
        let mut vm = Vm::default();
        reaches(
            &mut vm,
            &alloc::format!(
                "(let ((s {expr})) (string-set! s 0 #\\a) (list (string-length s) (char->integer (string-ref s 768))))"
            ),
            primitive,
        );
        for _ in 0..3 {
            vm.try_collect_garbage().unwrap();
            assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
            assert!(
                vm.native_work
                    .as_ref()
                    .is_some_and(|work| work.name() == primitive)
            );
        }
        loop {
            if let RunState::Complete(result) = vm.run_slice(10).unwrap() {
                assert_eq!(result.values, ["(769 128578)"]);
                break;
            }
        }
    }
}

#[test]
fn cancelled_copy_does_not_publish_and_same_vm_retries() {
    let mut vm = Vm::default();
    vm.eval("(define source (make-string 600 #\\a)) (define result 'old)")
        .unwrap();
    reaches(
        &mut vm,
        "(set! result (substring source 1 599))",
        "substring",
    );
    vm.run_slice(1).unwrap();
    vm.cancel();
    assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
    vm.try_collect_garbage().unwrap();
    assert_eq!(vm.eval("result").unwrap().values, ["old"]);
    assert_eq!(vm.eval("(set! result (substring source 1 599)) (string-set! result 0 #\\b) (list (char->integer (string-ref source 1)) (char->integer (string-ref result 0)))").unwrap().values, ["(97 98)"]);
}

#[test]
fn symbol_to_string_yields_in_count_and_copy_and_preserves_unicode() {
    let mut vm = Vm::default();
    let name = "aβ中🙂".repeat(215);
    vm.eval(&alloc::format!("(define sym (string->symbol \"{name}\"))"))
        .unwrap();
    reaches(&mut vm, "(symbol->string sym)", "symbol->string");
    let mut yields = 0;
    while vm
        .native_work
        .as_ref()
        .is_some_and(|work| work.name() == "symbol->string")
    {
        vm.try_collect_garbage().unwrap();
        if let RunState::Complete(result) = vm.run_slice(1).unwrap() {
            assert_eq!(result.values, [alloc::format!("\"{name}\"")]);
            assert!(yields >= 15);
            return;
        }
        yields += 1;
    }
    assert!(yields >= 15);
    loop {
        if let RunState::Complete(result) = vm.run_slice(1).unwrap() {
            assert_eq!(result.values, [alloc::format!("\"{name}\"")]);
            break;
        }
    }
}

#[test]
fn symbol_to_string_cancelled_in_either_pass_can_retry() {
    let mut vm = Vm::default();
    vm.eval("(define sym (string->symbol (make-string 1024 #\\a))) (define dst 'old)")
        .unwrap();
    for steps in [1, 5] {
        reaches(&mut vm, "(set! dst (symbol->string sym))", "symbol->string");
        for _ in 0..steps {
            assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
        }
        assert!(
            vm.native_work
                .as_ref()
                .is_some_and(|work| work.name() == "symbol->string")
        );
        vm.cancel();
        assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
        vm.try_collect_garbage().unwrap();
        assert_eq!(vm.eval("dst").unwrap().values, ["old"]);
    }
    assert_eq!(
        vm.eval("(string-length (symbol->string sym))")
            .unwrap()
            .values,
        ["1024"]
    );
}
