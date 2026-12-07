use crate::{ErrorKind, RunState, Vm};

const INPUT: &str = "(define xs (let loop ((n 385) (tail '()))
    (if (zero? n) tail (loop (- n 1) (cons (vector n) tail)))))";

fn seek(vm: &mut Vm, name: &str, slice: usize) {
    let mut seen = 0;
    for _ in 0..256 {
        assert!(
            matches!(vm.run_slice(1).unwrap(), RunState::Yielded),
            "{name} completed before slice {slice}"
        );
        if vm
            .native_work
            .as_ref()
            .is_some_and(|work| work.name() == name)
        {
            seen += 1;
            if seen == slice {
                return;
            }
        }
    }
    panic!("{name} failed to reach slice {slice}");
}

fn finish(vm: &mut Vm) {
    for _ in 0..256 {
        vm.try_collect_garbage().unwrap();
        if matches!(vm.run_slice(1).unwrap(), RunState::Complete(_)) {
            return;
        }
    }
    panic!("copy did not finish");
}

#[test]
fn temporary_input_and_partial_result_survive_collection() {
    for (name, first, last) in [
        ("reverse", "(car result)", "(list-ref result 384)"),
        (
            "list->vector",
            "(vector-ref result 0)",
            "(vector-ref result 384)",
        ),
    ] {
        let mut vm = Vm::default();
        vm.eval(INPUT).unwrap();
        vm.start(&alloc::format!(
            "(define result ({name} (let ((p xs)) (set! xs #f) p)))"
        ))
        .unwrap();
        seek(&mut vm, name, 9);
        finish(&mut vm);
        let inspected = vm
            .eval(&alloc::format!(
                "(list (vector-ref {first} 0) (vector-ref {last} 0))"
            ))
            .unwrap();
        assert_eq!(
            inspected.values,
            [if name == "reverse" {
                "(385 1)"
            } else {
                "(1 385)"
            }]
        );
    }
}

#[test]
fn cancelled_copy_can_retry_without_publishing_partial_output() {
    for (name, step) in [
        ("reverse", 2),
        ("reverse", 9),
        ("list->vector", 3),
        ("list->vector", 9),
    ] {
        let mut vm = Vm::default();
        vm.eval(INPUT).unwrap();
        vm.eval("(define result 'old)").unwrap();
        let program = alloc::format!("(set! result ({name} xs))");
        vm.start(&program).unwrap();
        seek(&mut vm, name, step);
        vm.cancel();
        assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
        vm.try_collect_garbage().unwrap();
        assert_eq!(vm.eval("result").unwrap().values, ["old"]);
        vm.eval(&program).unwrap();
        let len = if name == "reverse" {
            "length"
        } else {
            "vector-length"
        };
        assert_eq!(
            vm.eval(&alloc::format!("({len} result)")).unwrap().values,
            ["385"]
        );
    }
}

#[test]
fn mutation_between_slices_rechecks_shapes_and_copied_values() {
    for (name, step) in [
        ("reverse", 2),
        ("reverse", 9),
        ("list->vector", 3),
        ("list->vector", 9),
    ] {
        let mut vm = Vm::default();
        vm.eval(INPUT).unwrap();
        let head = vm.eval("xs").unwrap().objects.remove(0);
        let marker = vm.eval("'changed").unwrap().objects.remove(0);
        let nil = vm.eval("'()").unwrap().objects.remove(0);
        let task = alloc::format!("(define result ({name} xs))");
        vm.start(&task).unwrap();
        seek(&mut vm, name, step);
        vm.set_pair_car(&head, &marker).unwrap();
        finish(&mut vm);
        let (pos, short) = if name == "reverse" {
            ("(list-ref result 384)", "(changed)")
        } else {
            ("(vector-ref result 0)", "#(changed)")
        };
        assert_eq!(vm.eval(pos).unwrap().values, ["changed"]);
        vm.start(&task).unwrap();
        seek(&mut vm, name, step);
        vm.set_pair_cdr(&head, &head).unwrap();
        vm.try_collect_garbage().unwrap();
        let error = vm.run_slice(256).unwrap_err();
        assert_eq!(
            (error.kind, error.message.as_str()),
            (ErrorKind::Type, "Cyclic list")
        );
        vm.set_pair_cdr(&head, &nil).unwrap();
        assert_eq!(
            vm.eval(&alloc::format!("({name} xs)")).unwrap().values,
            [short]
        );
    }
}

#[test]
fn short_copies_finish_inline_with_mutable_results() {
    let mut vm = Vm::default();
    for name in ["reverse", "list->vector"] {
        for length in [0, 1, 63, 64] {
            vm.start(&alloc::format!("({name} (let loop ((n {length}) (t '())) (if (= n 0) t (loop (- n 1) (cons n t)))))")).unwrap();
            loop {
                if matches!(vm.run_slice(1).unwrap(), RunState::Complete(_)) {
                    break;
                }
                assert!(
                    vm.native_work
                        .as_ref()
                        .is_none_or(|work| work.name() != name)
                );
            }
        }
        let error = vm
            .eval(&alloc::format!("({name} (cons 'a 'tail))"))
            .unwrap_err();
        assert_eq!(
            (error.kind, error.message.as_str()),
            (ErrorKind::Type, "Expected pair")
        );
    }
    assert_eq!(vm.eval("(let ((xs (reverse '(1 2))) (v (list->vector '(3 4)))) (set-car! xs 5) (vector-set! v 0 6) (list xs v))").unwrap().values, ["((5 1) #(6 4))"]);
}
