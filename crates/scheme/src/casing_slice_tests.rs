use crate::{ErrorKind, RunState, Vm};
use alloc::format;

fn enter(vm: &mut Vm, source: &str, name: &str) {
    vm.start(source).unwrap();
    for _ in 0..4096 {
        if vm.native_work.as_ref().is_some_and(|w| w.name() == name) {
            return;
        }
        if !matches!(vm.run_slice(1).unwrap(), RunState::Yielded) {
            break;
        }
    }
    panic!("{name} ran to completion without yielding");
}

#[test]
fn casing_steps_retain_inputs_through_measurement_and_output() {
    let sample = "Straße ΣΟΣ ";
    for (name, mapped) in [
        ("string-upcase", "STRASSE ΣΟΣ "),
        ("string-downcase", "straße σος "),
        ("string-titlecase", "Straße Σος "),
        ("string-foldcase", "strasse σοσ "),
    ] {
        let mut vm = Vm::default();
        let source = format!(
            "(string=? ({name} (string-copy \"{}\")) \"{}\")",
            sample.repeat(96),
            mapped.repeat(96)
        );
        enter(&mut vm, &source, name);
        let mut slices = 0;
        while vm.native_work.as_ref().is_some_and(|w| w.name() == name) {
            vm.try_collect_garbage().unwrap();
            assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
            slices += 1;
            assert!(slices < 150);
        }
        assert!(slices >= 7);
        let RunState::Complete(value) = vm.run_slice(4096).unwrap() else {
            panic!("missing result")
        };
        assert_eq!(value.values, ["#t"]);
    }
}

#[test]
fn title_and_final_sigma_cross_long_ignorable_runs() {
    let marks = "\u{301}".repeat(769);
    let mut vm = Vm::default();
    for (source, lower, title) in [
        (
            format!("AΣ{marks}1"),
            format!("aς{marks}1"),
            format!("Aς{marks}1"),
        ),
        (
            format!("AΣ{marks}B"),
            format!("aσ{marks}b"),
            format!("Aσ{marks}b"),
        ),
        (
            format!("a'{marks}B"),
            format!("a'{marks}b"),
            format!("A'{marks}b"),
        ),
    ] {
        let program = format!(
            "(let ((s \"{source}\")) (and (string=? (string-downcase s) \"{lower}\") (string=? (string-titlecase s) \"{title}\")))"
        );
        assert_eq!(vm.eval(&program).unwrap().values, ["#t"]);
    }
}

#[test]
fn casing_cancel_keeps_old_binding_and_input_for_retry() {
    for name in [
        "string-upcase",
        "string-downcase",
        "string-foldcase",
        "string-titlecase",
    ] {
        let mut vm = Vm::default();
        vm.eval(r"(define keep 'old) (define s (make-string 1025 #\a))")
            .unwrap();
        let program = format!("(set! keep ({name} s))");
        enter(&mut vm, &program, name);
        vm.cancel();
        assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
        vm.try_collect_garbage().unwrap();
        assert_eq!(vm.eval("keep").unwrap().values, ["old"]);
        vm.eval(&program).unwrap();
        assert_eq!(
            vm.eval("(list (string-length keep) (string-length s))")
                .unwrap()
                .values,
            ["(1025 1025)"]
        );
    }
}
