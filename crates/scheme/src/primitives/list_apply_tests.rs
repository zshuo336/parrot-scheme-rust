use crate::{ErrorKind, RunState, Vm};

const SETUP: &str =
    "(define xs (let loop ((n 193) (p '())) (if (zero? n) p (loop (- n 1) (cons n p)))))
    (define calls 0) (define result 'old)
    (define (capture . args) (set! calls (+ calls 1)) args)";

fn seek(vm: &mut Vm, name: &str, target: usize) {
    let mut seen = 0;
    for _ in 0..2048 {
        assert!(
            matches!(vm.run_slice(1).unwrap(), RunState::Yielded),
            "{name} finished before slice {target}"
        );
        if vm.native_work.as_ref().is_some_and(|w| w.name() == name) {
            seen += 1;
            if seen == target {
                return;
            }
        }
    }
    panic!("missing slice of {name}");
}

fn finish(vm: &mut Vm) {
    for _ in 0..1024 {
        if matches!(vm.run_slice(1).unwrap(), RunState::Complete(_)) {
            return;
        }
        if vm.native_work.is_some() {
            vm.try_collect_garbage().unwrap();
        }
    }
    panic!("apply did not finish");
}

#[test]
fn cancel_and_retry_calls_target_exactly_once() {
    let mut vm = Vm::default();
    vm.eval(SETUP).unwrap();
    let task = "(set! result (apply capture 'a 'b xs))";
    vm.start(task).unwrap();
    seek(&mut vm, "apply", 2);
    vm.cancel();
    assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
    vm.try_collect_garbage().unwrap();
    assert_eq!(vm.eval("(list calls result)").unwrap().values, ["(0 old)"]);
    vm.start(task).unwrap();
    seek(&mut vm, "apply", 1);
    finish(&mut vm);
    assert_eq!(vm.eval("(list calls (car result) (cadr result) (caddr result) (length result) (list-ref result 194))").unwrap().values,["(1 a b 1 195 193)"]);
}

#[test]
fn rewire_rechecks_shape_and_preserves_fixed_arguments() {
    let mut vm = Vm::default();
    vm.eval(SETUP).unwrap();
    let head = vm.eval("xs").unwrap().objects.remove(0);
    let nil = vm.eval("'()").unwrap().objects.remove(0);
    let marker = vm.eval("'new").unwrap().objects.remove(0);
    let task = "(set! result (apply capture 'fixed xs))";
    vm.start(task).unwrap();
    seek(&mut vm, "apply", 2);
    vm.set_pair_cdr(&head, &head).unwrap();
    vm.try_collect_garbage().unwrap();
    let err = vm.run_slice(32).unwrap_err();
    assert_eq!(
        (err.kind, err.message.as_str()),
        (ErrorKind::Type, "Cyclic list")
    );
    vm.set_pair_cdr(&head, &nil).unwrap();
    vm.set_pair_car(&head, &marker).unwrap();
    vm.eval(task).unwrap();
    assert_eq!(
        vm.eval("(list result calls)").unwrap().values,
        ["((fixed new) 1)"]
    );
}

#[test]
fn changed_element_replaces_already_gathered_argument() {
    let mut vm = Vm::default();
    vm.eval(SETUP).unwrap();
    let head = vm.eval("xs").unwrap().objects.remove(0);
    let marker = vm.eval("'new").unwrap().objects.remove(0);
    vm.start("(set! result (apply capture 'a 'b xs))").unwrap();
    seek(&mut vm, "apply", 2);
    vm.set_pair_car(&head, &marker).unwrap();
    vm.try_collect_garbage().unwrap();
    finish(&mut vm);
    assert_eq!(
        vm.eval("(list (car result) (cadr result) (caddr result) (length result) calls)")
            .unwrap()
            .values,
        ["(a b new 195 1)"]
    );
}

#[test]
fn wide_fixed_prefix_is_sliced_in_order() {
    let mut vm = Vm::default();
    vm.eval(SETUP).unwrap();
    let args = (0..193)
        .map(|n| alloc::format!("{n}"))
        .collect::<alloc::vec::Vec<_>>()
        .join(" ");
    let src = alloc::format!("(set! result (apply capture {args} '(tail)))");
    vm.start(&src).unwrap();
    seek(&mut vm, "apply", 2);
    vm.try_collect_garbage().unwrap();
    finish(&mut vm);
    let expected=vm.eval("(equal? result (let loop ((n 192) (p '(tail))) (if (< n 0) p (loop (- n 1) (cons n p)))))").unwrap();
    assert_eq!(expected.values, ["#t"]);
}

#[test]
fn sole_owner_of_target_and_arguments_survives_gc_and_returns_multiple_values() {
    let mut vm = Vm::default();
    vm.eval(SETUP).unwrap();
    vm.start("(set! result (call-with-values (lambda ()
        (apply (let ((saved (vector 'ok))) (lambda (f . t) (values (vector-ref saved 0) f (length t))))
            (vector 'fixed) (let ((p xs)) (set! xs #f) p))) list))").unwrap();
    seek(&mut vm, "apply", 1);
    vm.try_collect_garbage().unwrap();
    finish(&mut vm);
    assert_eq!(vm.eval("result").unwrap().values, ["(ok #(fixed) 193)"]);
}

#[test]
fn resumed_target_can_yield_again_or_tail_call() {
    let mut vm = Vm::default();
    vm.eval(SETUP).unwrap();
    vm.start("(set! result (apply + xs))").unwrap();
    seek(&mut vm, "apply", 1);
    seek(&mut vm, "+", 1);
    finish(&mut vm);
    assert_eq!(vm.eval("result").unwrap().values, ["18721"]);
    assert_eq!(vm.eval("(letrec ((loop (lambda (n . rest) (if (zero? n) (length rest) (apply loop (- n 1) xs))))) (loop 120))").unwrap().values,["193"]);
}

#[test]
fn malformed_tail_takes_precedence_over_uncallable_target() {
    let mut vm = Vm::default();
    for (src, msg) in [
        ("(apply #f (cons 'a 'dotted))", "Expected pair"),
        (
            "(let ((x (list 1))) (set-cdr! x x) (apply #f x))",
            "Cyclic list",
        ),
    ] {
        let error = vm.eval(src).unwrap_err();
        assert_eq!((error.kind, error.message.as_str()), (ErrorKind::Type, msg));
    }
    assert_eq!(
        vm.eval("(list (apply list '()) (apply list 1 2 '(3 4)))")
            .unwrap()
            .values,
        ["(() (1 2 3 4))"]
    );
}
