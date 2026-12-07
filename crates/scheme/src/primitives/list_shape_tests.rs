use crate::{ErrorKind, RunState, Vm};

fn long_walk(name: &str, expected: &str) {
    let mut vm = Vm::default();
    vm.eval(
        "(define xs (let loop ((i 385) (tail '()))
                 (if (= i 0) tail (loop (- i 1) (cons i tail)))))
             (define result 'old)",
    )
    .unwrap();
    let source = alloc::format!("(set! result ({name} xs)) result");
    for cancel in [false, true] {
        vm.eval("(set! result 'old)").unwrap();
        vm.start(&source).unwrap();
        let mut slices = 0;
        loop {
            match vm.run_slice(1).unwrap() {
                RunState::Yielded => {
                    if vm.native_work.as_ref().is_some_and(|w| w.name() == name) {
                        slices += 1;
                        vm.try_collect_garbage().unwrap();
                        if cancel && slices == 3 {
                            vm.cancel();
                            assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
                            break;
                        }
                    }
                }
                RunState::Complete(done) => {
                    assert!(!cancel);
                    assert_eq!(done.values, [expected]);
                    assert!(slices >= 6, "{name} yielded {slices} times");
                    break;
                }
                #[cfg(feature = "std")]
                RunState::Waiting { .. } => panic!("unexpected wait"),
            }
        }
        if cancel {
            assert_eq!(vm.eval("result").unwrap().values, ["old"]);
            assert_eq!(vm.eval(&source).unwrap().values, [expected]);
        }
    }
}

#[test]
fn length_yields_survives_gc_and_can_be_cancelled() {
    long_walk("length", "385");
}

#[test]
fn proper_list_predicate_yields_survives_gc_and_can_be_cancelled() {
    long_walk("list?", "#t");
}

#[test]
fn suspended_walk_retains_a_temporary_list_through_gc() {
    let mut vm = Vm::default();
    for (name, expected) in [("length", "385"), ("list?", "#t")] {
        vm.start(&alloc::format!(
            "({name} (let loop ((n 385) (tail '()))
                (if (= n 0) tail (loop (- n 1) (cons n tail)))))"
        ))
        .unwrap();
        let mut collections = 0;
        loop {
            if let RunState::Complete(done) = vm.run_slice(1).unwrap() {
                assert_eq!(done.values, [expected]);
                break;
            }
            if vm.native_work.as_ref().is_some_and(|w| w.name() == name) {
                vm.try_collect_garbage().unwrap();
                collections += 1;
            }
        }
        assert_eq!(collections, 6);
    }
}

#[test]
fn cycle_budget_matches_first_repeat_for_different_entries_and_periods() {
    use super::{Action, list_shape::ListShape};
    use crate::{
        ResourceLimits,
        heap::{Object, Value},
        resources::ResourceBudget,
    };
    let mut vm = Vm::default();
    for (prefix, period) in [
        (0usize, 1usize),
        (0, 7),
        (6, 1),
        (6, 3),
        (7, 3),
        (16, 7),
        (64, 64),
        (129, 65),
        (129, 128),
    ] {
        vm.attach_budget(None);
        let distinct = prefix + period;
        let mut head = Value::Nil;
        let mut cells = alloc::vec::Vec::new();
        for _ in 0..distinct {
            head = vm
                .heap
                .alloc(Object::Pair(Value::Boolean(true), head, true))
                .unwrap();
            cells.push(head.clone());
        }
        vm.heap
            .replace(
                &cells[0],
                Object::Pair(
                    Value::Boolean(true),
                    cells[distinct - 1 - prefix].clone(),
                    true,
                ),
            )
            .unwrap();
        let n = distinct as u64;
        for (allocation, work, kind, message, consumed, visits) in [
            (
                n * 48 - 1,
                n + 1,
                ErrorKind::Resource,
                "Allocation budget exhausted",
                n - 1,
                n,
            ),
            (
                n * 48,
                n,
                ErrorKind::Resource,
                "Work budget exhausted",
                n,
                n,
            ),
            (n * 48, n + 1, ErrorKind::Type, "Cyclic list", n, n + 1),
        ] {
            let limits = ResourceLimits {
                allocation_bytes: allocation,
                work_units: work,
                source_bytes: 0,
                snapshot_bytes: 0,
            };
            vm.attach_budget(Some(ResourceBudget::new(limits).unwrap()));
            let mut collected = alloc::vec![Value::Nil];
            let failure = vm.append_elements(&head, &mut collected).unwrap_err();
            let usage = vm.resources();
            assert_eq!((failure.kind, failure.message.as_str()), (kind, message));
            assert_eq!(
                (usage.allocation_bytes, usage.work_units),
                (consumed * 48, visits)
            );
            assert_eq!(collected.len(), 1 + consumed as usize);
            assert_eq!(collected[0], Value::Nil);
            assert!(collected[1..].iter().all(|v| v == &Value::Boolean(true)));
        }
        // After k rounds the two cursors coincide when k is a positive multiple
        // of the period and the slow cursor has reached the cycle.
        let reads = 3 * (prefix.div_ceil(period).max(1) * period) as u64;
        for work_units in [reads - 1, reads] {
            for predicate in [false, true] {
                vm.attach_budget(Some(
                    ResourceBudget::new(ResourceLimits {
                        allocation_bytes: 1,
                        work_units,
                        source_bytes: 0,
                        snapshot_bytes: 0,
                    })
                    .unwrap(),
                ));
                let result = ListShape::start(&mut vm, head.clone(), predicate);
                if work_units < reads {
                    assert_eq!(result.err().unwrap().kind, ErrorKind::Resource);
                } else if predicate {
                    assert!(
                        matches!(result,Ok(Action::Return(vals)) if vals == [Value::Boolean(false)])
                    );
                } else {
                    let err = result.err().unwrap();
                    assert_eq!(
                        (err.kind, err.message.as_str()),
                        (ErrorKind::Type, "Expected proper list")
                    );
                }
                let usage = vm.resources();
                assert_eq!((usage.allocation_bytes, usage.work_units), (0, work_units));
            }
        }
    }
}

#[test]
fn host_cdr_write_while_yielded_rechecks_shape_from_the_original_head() {
    let mut vm = Vm::default();
    let head = vm
        .eval(
            "(define xs (let loop ((n 385) (p '()))
                (if (= n 0) p (loop (- n 1) (cons #t p))))) xs",
        )
        .unwrap()
        .objects
        .remove(0);
    let nil = vm.eval("'()").unwrap().objects.remove(0);
    vm.start("(list? xs)").unwrap();
    while vm.native_work.as_ref().is_none_or(|w| w.name() != "list?") {
        assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
    }
    vm.set_pair_cdr(&head, &head).unwrap();
    vm.try_collect_garbage().unwrap();
    loop {
        if let RunState::Complete(done) = vm.run_slice(1).unwrap() {
            assert_eq!(done.values, ["#f"]);
            break;
        }
    }
    vm.set_pair_cdr(&head, &nil).unwrap();
    assert_eq!(vm.eval("(length xs)").unwrap().values, ["1"]);
}

#[test]
fn dotted_tails_and_empty_lists_preserve_results_and_errors() {
    let mut vm = Vm::default();
    assert_eq!(
        vm.eval("(list (length '()) (list? '()) (list? 7) (list? '(1 . 7)) (list? '(1 . #())))")
            .unwrap()
            .values,
        ["(0 #t #f #f #f)"]
    );
    for tail in ["7", "'tag", "'#()"] {
        let err = vm
            .eval(&alloc::format!("(length (cons 'a {tail}))"))
            .unwrap_err();
        assert_eq!(
            (err.kind, err.message.as_str()),
            (ErrorKind::Type, "Expected proper list")
        );
    }
}
