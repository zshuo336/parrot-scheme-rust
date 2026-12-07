use super::call;
use crate::{
    ErrorKind, ResourceLimits, RunState, Vm,
    heap::{Object, Value},
    resources::ResourceBudget,
};

const SETUP: &str =
    "(define xs (let loop ((n 385) (p '())) (if (zero? n) p (loop (- n 1) (cons (vector n) p)))))
    (define suffix (cons 'tail 'end)) (define result 'old)";
const TASK: &str = "(set! result (append '(first) xs suffix))";

fn seek(vm: &mut Vm, target: usize) {
    let mut seen = 0;
    for _ in 0..100 {
        assert!(
            matches!(vm.run_slice(1).unwrap(), RunState::Yielded),
            "append completed before slice {target}"
        );
        if vm
            .native_work
            .as_ref()
            .is_some_and(|work| work.name() == "append")
        {
            seen += 1;
            if seen == target {
                return;
            }
        }
    }
    panic!("append did not reach slice {target}");
}

fn finish(vm: &mut Vm) {
    for _ in 0..256 {
        vm.try_collect_garbage().unwrap();
        if matches!(vm.run_slice(1).unwrap(), RunState::Complete(_)) {
            return;
        }
    }
    panic!("append did not finish");
}

#[test]
fn preserves_final_identity_dotted_and_cyclic_tails() {
    let mut vm = Vm::default();
    let result = vm
        .eval(
            "(let* ((t (cons 'x 'y)) (x (list 1)) (v (append x t)))
        (set-car! x 99) (set-cdr! t t)
        (list (append) (eq? (append t) t) (eq? (cdr v) t) (eq? (append '() t) t)
            (car v) (append '(a) '(b) 'c)))",
        )
        .unwrap();
    assert_eq!(result.values, ["(() #t #t #t 1 (a b . c))"]);
}

#[test]
fn partial_output_and_temporary_inputs_survive_gc() {
    let mut vm = Vm::default();
    vm.eval(SETUP).unwrap();
    vm.start("(set! result (append (list (vector 9)) (let ((p xs)) (set! xs #f) p) suffix))")
        .unwrap();
    seek(&mut vm, 2);
    finish(&mut vm);
    assert_eq!(
        vm.eval(
            "(list (vector-ref (car result) 0) (vector-ref (list-ref result 1) 0)
        (vector-ref (list-ref result 385) 0) (eq? (list-tail result 386) suffix))"
        )
        .unwrap()
        .values,
        ["(9 1 385 #t)"]
    );
}

#[test]
fn cancellation_in_either_phase_leaves_previous_result() {
    let mut vm = Vm::default();
    vm.eval(SETUP).unwrap();
    for step in [2, 9] {
        vm.start(TASK).unwrap();
        seek(&mut vm, step);
        vm.cancel();
        assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
        vm.try_collect_garbage().unwrap();
        assert_eq!(vm.eval("result").unwrap().values, ["old"]);
    }
    vm.eval(TASK).unwrap();
    assert_eq!(
        vm.eval("(eq? (list-tail result 386) suffix)")
            .unwrap()
            .values,
        ["#t"]
    );
}

#[test]
fn edits_to_previous_arguments_restart_gathering_and_construction() {
    for step in [2, 9] {
        let mut vm = Vm::default();
        vm.eval(SETUP).unwrap();
        let first = vm
            .eval("(define prefix (list 'before)) prefix")
            .unwrap()
            .objects
            .remove(0);
        let marker = vm.eval("'after").unwrap().objects.remove(0);
        let nil = vm.eval("'()").unwrap().objects.remove(0);
        let src = "(set! result (append prefix xs suffix))";
        vm.start(src).unwrap();
        seek(&mut vm, step);
        vm.set_pair_car(&first, &marker).unwrap();
        finish(&mut vm);
        assert_eq!(vm.eval("(car result)").unwrap().values, ["after"]);
        vm.start(src).unwrap();
        seek(&mut vm, step);
        vm.set_pair_cdr(&first, &first).unwrap();
        vm.try_collect_garbage().unwrap();
        let error = vm.run_slice(256).unwrap_err();
        assert_eq!(
            (error.kind, error.message.as_str()),
            (ErrorKind::Type, "Cyclic list")
        );
        vm.set_pair_cdr(&first, &nil).unwrap();
        vm.eval(src).unwrap();
        assert_eq!(
            vm.eval("(eq? (list-tail result 386) suffix)")
                .unwrap()
                .values,
            ["#t"]
        );
    }
}

#[test]
fn many_empty_prefix_arguments_also_yield() {
    let mut vm = Vm::default();
    vm.eval(
        "(define suffix (vector 7)) (define result #f)
        (define args (let loop ((n 385) (p (list suffix)))
            (if (zero? n) p (loop (- n 1) (cons '() p)))))",
    )
    .unwrap();
    vm.start("(set! result (apply append args))").unwrap();
    seek(&mut vm, 4);
    finish(&mut vm);
    assert_eq!(vm.eval("(eq? result suffix)").unwrap().values, ["#t"]);
}

#[test]
fn quota_and_error_order_match_unsliced_prefix_copy() {
    let mut vm = Vm::default();
    let mut head = Value::Nil;
    for _ in 0..130 {
        head = vm
            .heap
            .alloc(Object::Pair(Value::Boolean(true), head, true))
            .unwrap();
    }
    for later in [Value::Nil, Value::Boolean(false)] {
        let args = alloc::vec![head.clone(), later.clone(), Value::Boolean(true)];
        for (bytes, work) in [
            (47, 2000),
            (48 * 130 - 1, 2000),
            (48 * 130, 2000),
            (65000, 130),
            (65000, 160),
            (65000, 2000),
        ] {
            let limits = ResourceLimits {
                allocation_bytes: bytes,
                work_units: work,
                snapshot_bytes: 0,
                source_bytes: 0,
            };
            vm.attach_budget(Some(ResourceBudget::new(limits).unwrap()));
            let old = (|| {
                let mut elements = alloc::vec::Vec::new();
                for prefix in &args[..2] {
                    vm.charge_work(1)?;
                    vm.append_elements(prefix, &mut elements)?;
                }
                vm.list(&elements, args[2].clone(), true)
            })();
            let usage = vm.resources();
            vm.attach_budget(Some(ResourceBudget::new(limits).unwrap()));
            let new = call(&mut vm, "append", args.clone());
            assert_eq!(
                old.err().map(|e| (e.kind, e.message)),
                new.err().map(|e| (e.kind, e.message))
            );
            assert_eq!(vm.resources(), usage, "{bytes} bytes, {work} work");
        }
    }
}
