use crate::{ErrorKind, RunState, Vm};
use alloc::format;

fn pending(vm: &Vm, name: &str) -> bool {
    vm.native_work.as_ref().is_some_and(|w| w.name() == name)
}

fn reach(vm: &mut Vm, name: &str, args: &str) {
    vm.start(&format!("(set! saved (apply {name} {args}))"))
        .unwrap();
    for _ in 0..256 {
        if pending(vm, name) {
            return;
        }
        assert!(
            matches!(vm.run_slice(1).unwrap(), RunState::Yielded),
            "{name} did not yield"
        );
    }
    panic!("{name} did not suspend during comparison");
}

fn fixture() -> Vm {
    let mut vm = Vm::default();
    vm.eval(r"(define saved 'old) (define chars (string->list (make-string 257 #\x3c2)))")
        .unwrap();
    vm
}

#[test]
fn all_ten_predicates_bound_dispatch_and_compare_across_boundaries() {
    let mut vm = fixture();
    // Greek final sigma and capital sigma have the same simple case fold.
    vm.eval(r"(define mixed (append chars (list #\x3a3)))")
        .unwrap();
    for (name, expected) in [
        ("char=?", "#f"),
        ("char<?", "#f"),
        ("char>?", "#f"),
        ("char<=?", "#f"),
        ("char>=?", "#t"),
        ("char-ci=?", "#t"),
        ("char-ci<?", "#f"),
        ("char-ci>?", "#f"),
        ("char-ci<=?", "#t"),
        ("char-ci>=?", "#t"),
    ] {
        reach(&mut vm, name, "mixed");
        let mut slices = 0;
        while pending(&vm, name) {
            vm.try_collect_garbage().unwrap();
            vm.run_slice(1).unwrap();
            slices += 1;
        }
        assert_eq!(slices, 5, "{name}");
        while vm.is_running() {
            vm.run_slice(64).unwrap();
        }
        assert_eq!(vm.eval("saved").unwrap().values, [expected], "{name}");
    }
    assert_eq!(vm.eval(r"(list (char-ci<? #\a #\B #\c) (char-ci>? #\C #\b #\A) (char<? #\A #\B) (char>? #\z #\a))").unwrap().values, ["(#t #t #t #t)"]);
}

#[test]
fn invalid_last_argument_still_fails_after_a_false_pair_and_gc() {
    let mut vm = fixture();
    for (name, kind) in [
        ("char<?", ErrorKind::Type),
        ("char-ci<?", ErrorKind::Assertion),
    ] {
        reach(&mut vm, name, "(append chars (list (vector 7)))");
        loop {
            vm.try_collect_garbage().unwrap();
            match vm.run_slice(1) {
                Ok(RunState::Yielded) => {}
                Err(error) => {
                    assert_eq!(error.kind, kind);
                    break;
                }
                Ok(_) => panic!("late invalid character accepted"),
            }
        }
        assert_eq!(vm.eval("saved").unwrap().values, ["old"]);
    }
}

#[test]
fn cancelled_comparison_releases_arguments_and_vm_remains_usable() {
    let mut vm = fixture();
    for name in ["char=?", "char-ci=?"] {
        reach(&mut vm, name, "chars");
        assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
        assert!(pending(&vm, name));
        vm.cancel();
        assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
        vm.try_collect_garbage().unwrap();
        assert_eq!(
            vm.eval("(list saved (length chars))").unwrap().values,
            ["(old 257)"]
        );
        assert_eq!(
            vm.eval(&format!("({name} #\\a)")).unwrap_err().kind,
            ErrorKind::Arity
        );
    }
}
