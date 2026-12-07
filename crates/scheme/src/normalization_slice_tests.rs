use crate::{ErrorKind, RunState, Vm};

#[test]
fn hangul_composition_fits_the_available_result_heap() {
    let mut observed = Vec::new();
    for form in ["nfc", "nfkc"] {
        let mut vm = Vm::new(crate::Limits {
            heap_bytes: 4 << 20,
            ..Default::default()
        })
        .unwrap();
        let input = vm
            .heap
            .alloc(Object::String(alloc::vec!['\u{ac01}'; 1024], false))
            .unwrap();
        let overhead = core::mem::size_of::<Object>();
        let result_room = overhead + 1024 * core::mem::size_of::<char>();
        let filler = vm.limits.heap_bytes - vm.heap.bytes - overhead - result_room;
        vm.heap
            .alloc(Object::Bytevector(alloc::vec![0; filler], false))
            .unwrap();
        assert_eq!(vm.limits.heap_bytes - vm.heap.bytes, result_room);
        let result = crate::primitives::call(
            &mut vm,
            &format!("string-normalize-{form}"),
            alloc::vec![input],
        );
        match result {
            Ok(Action::Return(values)) => {
                let Object::String(chars, true) = vm.heap.get(&values[0]).unwrap() else {
                    panic!("string result")
                };
                assert_eq!(chars.len(), 1024);
                assert!(chars.iter().all(|c| *c == '\u{ac01}'));
            }
            Err(error) => observed.push((form, error.message)),
            _ => panic!("idle VM must deliver the result"),
        }
    }
    assert!(
        observed.is_empty(),
        "result allocation failures: {observed:?}"
    );
}
use crate::{heap::Object, primitives::Action};
use alloc::{format, vec::Vec};

#[test]
fn four_normalization_forms_yield_keep_the_temporary_input_and_cancel() {
    let mut vm = Vm::default();
    let mut missing = Vec::new();
    for form in ["nfd", "nfkd", "nfc", "nfkc"] {
        let name = format!("string-normalize-{form}");
        let program = format!("(string-length ({name} (make-string 769 (integer->char 233))))");
        vm.start(&program).unwrap();
        while vm
            .native_work
            .as_ref()
            .is_none_or(|work| work.name() != name)
        {
            if matches!(vm.run_slice(1).unwrap(), RunState::Complete(_)) {
                missing.push(form);
                break;
            }
        }
        if !vm.is_running() {
            continue;
        }
        vm.try_collect_garbage().unwrap();
        assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
        vm.cancel();
        assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
        let expected = if form.ends_with('d') { "1538" } else { "769" };
        assert_eq!(vm.eval(&program).unwrap().values, [expected]);
    }
    assert!(missing.is_empty(), "no pause in {missing:?}");
}

#[test]
fn reordering_compares_across_slices_and_keeps_equal_classes_stable() {
    let mut vm = Vm::default();
    // U+0345 has class 240; the later two accents have the same class (230).
    let program = r#"(let* ((input (string-append "a" (make-string 520 (integer->char #x345))
                                    (string (integer->char #x301) (integer->char #x300))))
                            (s (string-normalize-nfd input)))
                       (list (string-length s) (char->integer (string-ref s 1))
                             (char->integer (string-ref s 2)) (char->integer (string-ref s 522))))"#;
    vm.start(program).unwrap();
    let mut turns = 0;
    loop {
        if vm
            .native_work
            .as_ref()
            .is_some_and(|w| w.name() == "string-normalize-nfd")
        {
            turns += 1;
            vm.try_collect_garbage().unwrap();
        }
        if let RunState::Complete(result) = vm.run_slice(1).unwrap() {
            assert_eq!(result.values, ["(523 769 768 837)"]);
            break;
        }
    }
    assert!(turns >= 5, "normalization had {turns} scheduled turns");
}

#[test]
fn swap_limit_counts_each_inversion_across_slices() {
    let mut vm = Vm::default();
    let mut chars = alloc::vec!['\u{345}'; 513];
    chars.push('\u{301}');
    let input = vm.heap.alloc(Object::String(chars, false)).unwrap();
    vm.limits.stack_values = 512;
    let error =
        crate::primitives::call(&mut vm, "string-normalize-nfd", alloc::vec![input.clone()])
            .err()
            .unwrap();
    assert_eq!(error.kind, ErrorKind::Resource);
    assert_eq!(error.message, "Unicode normalization work limit exceeded");
    vm.limits.stack_values = 513;
    let Action::Return(result) =
        crate::primitives::call(&mut vm, "string-normalize-nfd", alloc::vec![input]).unwrap()
    else {
        panic!("idle VM must deliver the result");
    };
    let Object::String(chars, true) = vm.heap.get(&result[0]).unwrap() else {
        panic!("string result");
    };
    assert_eq!(chars[0], '\u{301}');
    assert_eq!(chars.len(), 514);
}
