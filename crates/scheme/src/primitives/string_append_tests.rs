use crate::{ErrorKind, RunState, Vm};

fn appending(vm: &Vm) -> bool {
    vm.native_work
        .as_ref()
        .is_some_and(|work| work.name() == "string-append")
}

fn reach(vm: &mut Vm, program: &str) {
    vm.start(program).unwrap();
    for _ in 0..500 {
        if appending(vm) {
            return;
        }
        assert!(
            matches!(vm.run_slice(1).unwrap(), RunState::Yielded),
            "append completed without yielding"
        );
    }
    panic!("append failed to reach a slice boundary");
}

#[test]
fn large_temporary_strings_survive_gc_in_both_passes() {
    let mut vm = Vm::default();
    reach(
        &mut vm,
        r#"(let ((s (string-append (make-string 769 #\x1f642) "" (make-string 257 #\a)))) (string-set! s 0 #\z) (list (string-length s) (char->integer (string-ref s 768)) (char->integer (string-ref s 769))))"#,
    );
    let mut steps = 0;
    while appending(&vm) {
        vm.try_collect_garbage().unwrap();
        assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
        steps += 1;
        assert!(steps < 20);
    }
    assert!(steps >= 7);
    loop {
        if let RunState::Complete(result) = vm.run_slice(50).unwrap() {
            assert_eq!(result.values, ["(1026 128578 97)"]);
            break;
        }
    }
}

#[test]
fn either_pass_can_cancel_before_publishing_the_result() {
    let mut vm = Vm::default();
    vm.eval(r#"(define saved 'old) (define x (make-string 2048 #\b))"#)
        .unwrap();
    for slices in [1, 10] {
        reach(&mut vm, "(set! saved (string-append x))");
        for _ in 0..slices {
            vm.run_slice(1).unwrap();
            assert!(appending(&vm));
        }
        vm.cancel();
        assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
        vm.try_collect_garbage().unwrap();
        assert_eq!(
            vm.eval("(list saved (string-length x))").unwrap().values,
            ["(old 2048)"]
        );
    }
    assert_eq!(
        vm.eval("(set! saved (string-append x)) (string-length saved)")
            .unwrap()
            .values,
        ["2048"]
    );
}

#[test]
fn empty_arguments_yield_and_late_type_error_allows_reuse() {
    let mut vm = Vm::default();
    vm.eval(r#"(define inputs (vector->list (make-vector 1024 "")))"#)
        .unwrap();
    reach(&mut vm, "(apply string-append inputs)");
    assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
    assert!(appending(&vm));
    loop {
        if let RunState::Complete(result) = vm.run_slice(100).unwrap() {
            assert_eq!(result.values, ["\"\""]);
            break;
        }
    }
    assert!(
        vm.eval(r#"(string-append (make-string 1025 #\a) #f)"#)
            .is_err()
    );
    assert_eq!(
        vm.eval(r#"(string-append "ok" "")"#).unwrap().values,
        ["\"ok\""]
    );
}
