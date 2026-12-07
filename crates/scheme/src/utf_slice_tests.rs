use crate::{ErrorKind, RunState, Vm};
use alloc::format;

#[test]
fn temporary_inputs_survive_gc_and_have_bounded_dispatch_counts() {
    let mut vm = Vm::default();
    for width in [8usize, 16, 32] {
        let endian = if width == 8 { "" } else { " 'big" };
        let bytes = 513 * width / 8;
        for (name, program, steps, expected) in [
            (
                format!("string->utf{width}"),
                format!(r"(bytevector-length (string->utf{width} (make-string 513 #\A){endian}))"),
                3,
                bytes,
            ),
            (
                format!("utf{width}->string"),
                format!("(string-length (utf{width}->string (make-bytevector {bytes} 0){endian}))"),
                bytes.div_ceil(256),
                513,
            ),
        ] {
            assert!(reach(&mut vm, &program, &name), "{name}");
            let mut seen = 0;
            loop {
                if vm.native_work.as_ref().is_some_and(|w| w.name() == name) {
                    seen += 1;
                    vm.try_collect_garbage().unwrap();
                }
                if let RunState::Complete(result) = vm.run_slice(1).unwrap() {
                    assert_eq!(result.values, [format!("{expected}")]);
                    break;
                }
            }
            assert_eq!(seen, steps, "{name}");
        }
    }
}

#[test]
fn direct_conversion_accounts_for_scalars_and_legacy_trailing_fragments() {
    use crate::{
        ResourceLimits,
        heap::{Object, Value},
        primitives::Action,
        resources::ResourceBudget,
    };
    use alloc::vec;
    let mut vm = Vm::default();
    for (name, octets, expected_units, expected) in [
        (
            "utf8->string",
            vec![0xf0, 0x9f, 0x98, 0x80, 0xed, 0xa0, 0x80],
            2,
            vec!['\u{1f600}', char::REPLACEMENT_CHARACTER],
        ),
        (
            "utf16->string",
            vec![0xfe, 0xff, 0xd8, 0x3d, 0xde, 0x00, 0xff],
            1,
            vec!['\u{1f600}', char::REPLACEMENT_CHARACTER],
        ),
        (
            "utf32->string",
            vec![0, 0, 0xfe, 0xff, 0, 0, 0, 65, 1, 2],
            1,
            vec!['A', char::REPLACEMENT_CHARACTER],
        ),
    ] {
        vm.attach_budget(None);
        let input = vm.heap.alloc(Object::Bytevector(octets, false)).unwrap();
        let mut args = vec![input];
        if name != "utf8->string" {
            args.push(Value::Symbol("little".into()));
        }
        vm.attach_budget(Some(
            ResourceBudget::new(ResourceLimits::default()).unwrap(),
        ));
        let Action::Return(values) = super::call(&mut vm, name, args).unwrap() else {
            panic!("idle VM must finish without scheduling")
        };
        assert_eq!(vm.resources().work_units, expected_units, "{name}");
        assert!(
            matches!(vm.heap.get(&values[0]).unwrap(), Object::String(text,true) if *text==expected)
        );
    }
}

fn reach(vm: &mut Vm, program: &str, name: &str) -> bool {
    vm.start(program).unwrap();
    for _ in 0..512 {
        if vm
            .native_work
            .as_ref()
            .is_some_and(|work| work.name() == name)
        {
            return true;
        }
        if matches!(vm.run_slice(1).unwrap(), RunState::Complete(_)) {
            return false;
        }
    }
    panic!("did not reach {name}");
}

#[test]
fn all_six_long_conversions_can_yield_cancel_and_retry_in_place() {
    let mut vm = Vm::default();
    vm.eval(r"(define text (make-string 1025 #\A)) (define answer #f)")
        .unwrap();
    let mut atomic = alloc::vec::Vec::new();
    for width in [8, 16, 32] {
        let endian = if width == 8 { "" } else { " 'little" };
        let encode = format!("string->utf{width}");
        let decode = format!("utf{width}->string");
        vm.eval(&format!("(define octets ({encode} text{endian}))"))
            .unwrap();
        for (name, input, expected) in [(&encode, "text", "octets"), (&decode, "octets", "text")] {
            vm.eval("(set! answer #f)").unwrap();
            let source = format!("(set! answer ({name} {input}{endian}))");
            if !reach(&mut vm, &source, name) {
                atomic.push(name.clone());
                continue;
            }
            assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
            assert!(vm.native_work.is_some());
            vm.try_collect_garbage().unwrap();
            vm.cancel();
            assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
            assert!(vm.native_work.is_none());
            assert_eq!(vm.eval("answer").unwrap().values, ["#f"]);
            vm.eval(&source).unwrap();
            assert_eq!(
                vm.eval(&format!("(equal? answer {expected})"))
                    .unwrap()
                    .values,
                ["#t"]
            );
        }
    }
    assert!(atomic.is_empty(), "no intermediate slice for {atomic:?}");
}

#[test]
fn scalar_and_malformed_sequences_cross_chunks_without_changing_results() {
    let mut vm = Vm::default();
    for (name, program, expected) in [
        (
            "utf8->string",
            r"(let ((b (make-bytevector 259 65))) (bytevector-u8-set! b 255 240) (bytevector-u8-set! b 256 159) (bytevector-u8-set! b 257 152) (bytevector-u8-set! b 258 128) (let ((s (utf8->string b))) (list (string-length s) (char->integer (string-ref s 255)))))",
            "(256 128512)",
        ),
        (
            "utf8->string",
            r"(let ((b (make-bytevector 258 65))) (bytevector-u8-set! b 255 226) (bytevector-u8-set! b 256 130) (let ((s (utf8->string b))) (list (string-length s) (char->integer (string-ref s 255)) (char->integer (string-ref s 256)))))",
            "(257 65533 65)",
        ),
        (
            "utf16->string",
            r"(let ((b (make-bytevector 259 0))) (bytevector-u16-set! b 254 #xd83d 'big) (bytevector-u16-set! b 256 #xde00 'big) (let ((s (utf16->string b 'big))) (list (string-length s) (char->integer (string-ref s 127)) (char->integer (string-ref s 128)))))",
            "(129 128512 65533)",
        ),
        (
            "utf16->string",
            r"(let ((b (make-bytevector 261 0))) (bytevector-u16-set! b 0 #xfeff 'little) (bytevector-u16-set! b 256 #xd800 'little) (bytevector-u16-set! b 258 65 'little) (let ((s (utf16->string b 'big))) (list (string-length s) (char->integer (string-ref s 127)) (char->integer (string-ref s 128)) (char->integer (string-ref s 129)))))",
            "(130 65533 65 65533)",
        ),
        (
            "utf32->string",
            r"(let ((b (make-bytevector 265 0))) (bytevector-u32-set! b 0 #xfeff 'little) (bytevector-u32-set! b 260 #x110000 'little) (let ((s (utf32->string b 'big))) (list (string-length s) (char->integer (string-ref s 64)) (char->integer (string-ref s 65)))))",
            "(66 65533 65533)",
        ),
    ] {
        assert!(reach(&mut vm, program, name));
        loop {
            vm.try_collect_garbage().unwrap();
            if let RunState::Complete(result) = vm.run_slice(1).unwrap() {
                assert_eq!(result.values, [expected], "{name}");
                break;
            }
        }
    }
}
