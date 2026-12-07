use crate::{ErrorKind, RunState, Vm};

fn constructing(vm: &Vm) -> bool {
    vm.native_work
        .as_ref()
        .is_some_and(|w| w.name() == "string")
}

fn reach(vm: &mut Vm, source: &str) {
    vm.start(source).unwrap();
    for _ in 0..256 {
        if constructing(vm) {
            return;
        }
        assert!(
            matches!(vm.run_slice(1).unwrap(), RunState::Yielded),
            "long string constructor completed without yielding"
        );
    }
    panic!("string constructor did not reach its first slice");
}

fn fixture() -> Vm {
    let mut vm = Vm::default();
    vm.eval(r"(define chars (string->list (string-append (make-string 511 #\a) (make-string 258 #\x1f642)))) (define saved 'old)").unwrap();
    vm
}

#[test]
fn long_constructor_yields_and_publishes_one_mutable_unicode_string() {
    let mut vm = fixture();
    reach(&mut vm, "(set! saved (apply string chars))");
    let mut slices = 0;
    while constructing(&vm) {
        vm.try_collect_garbage().unwrap();
        vm.run_slice(1).unwrap();
        slices += 1;
        assert!(slices <= 4);
    }
    assert_eq!(slices, 4);
    while vm.is_running() {
        vm.run_slice(64).unwrap();
    }
    assert_eq!(vm.eval(r"(string-set! saved 0 #\z) (list (string-length saved) (char->integer (string-ref saved 0)) (char->integer (string-ref saved 510)) (char->integer (string-ref saved 511)) (char->integer (string-ref saved 768)))").unwrap().values, ["(769 122 97 128578 128578)"]);
}

#[test]
fn cancellation_after_a_partial_constructor_keeps_the_old_binding() {
    let mut vm = fixture();
    reach(&mut vm, "(set! saved (apply string chars))");
    assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
    assert!(constructing(&vm));
    vm.cancel();
    assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
    vm.try_collect_garbage().unwrap();
    assert_eq!(
        vm.eval("(list saved (length chars))").unwrap().values,
        ["(old 769)"]
    );
    assert_eq!(
        vm.eval("(string-length (apply string chars))")
            .unwrap()
            .values,
        ["769"]
    );
}

#[test]
fn late_non_character_is_rejected_and_empty_string_still_works() {
    let mut vm = fixture();
    vm.eval("(define bad (append chars (list (vector 99))))")
        .unwrap();
    reach(&mut vm, "(set! saved (apply string bad))");
    let error = loop {
        vm.try_collect_garbage().unwrap();
        match vm.run_slice(1) {
            Ok(RunState::Yielded) => {}
            Err(error) => break error,
            Ok(_) => panic!("invalid character was accepted"),
        }
    };
    assert_eq!(error.kind, ErrorKind::Type);
    assert_eq!(
        vm.eval("(list saved (string-length (string)))")
            .unwrap()
            .values,
        ["(old 0)"]
    );
}
