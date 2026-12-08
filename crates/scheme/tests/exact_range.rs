use parrot_scheme_rust::{ErrorKind, Limits, ResourceLimits, Vm};

fn run(vm: &mut Vm, program: &str) -> String {
    let source = format!("(import (rnrs) (rnrs eval)) {program}");
    let result = vm.eval(&source).unwrap();
    assert_eq!(result.values.len(), 1);
    result.values[0].clone()
}

#[test]
fn source_string_port_and_eval_read_the_same_wide_binary_integer() {
    let literal = format!("#b1{}1", "0".repeat(69_999));
    let mut vm = Vm::default();
    assert_eq!(
        run(&mut vm, &format!("(= {literal} (+ (expt 2 70000) 1))")),
        "#t"
    );
    let source = r##"(define text (string-append "#b1" (make-string 69999 #\0) "1"))
        (define (valid? n) (and (= 70001 (bitwise-length n)) (= 2 (bitwise-bit-count n))))
        (list (valid? (string->number text)) (valid? (read (open-string-input-port text)))
              (valid? (eval (string->number text) (environment '(rnrs)))))"##;
    assert_eq!(run(&mut vm, source), "(#t #t #t)");
}

#[test]
fn wide_power_and_its_reciprocal_keep_the_mathematical_value() {
    let mut vm = Vm::default();
    let source = "(let ((z (expt 2 75000)) (q (expt 2 -75000)))
        (list (exact? q) (= (numerator q) 1) (= z (denominator q))
              (= z (bitwise-arithmetic-shift-left 1 75000)) (= (* z q) 1)))";
    assert_eq!(run(&mut vm, source), "(#t #t #t #t #t)");
}

#[test]
fn shift_storage_is_charged_before_materialization_and_vm_remains_reusable() {
    let mut vm = Vm::new(Limits {
        resources: ResourceLimits {
            allocation_bytes: 4 << 20,
            source_bytes: 1 << 20,
            snapshot_bytes: 0,
            ..Default::default()
        },
        ..Default::default()
    })
    .unwrap();
    let code =
        "(guard (c (else 'caught)) (bitwise-length (bitwise-arithmetic-shift-left 1 16000000)))";
    assert_eq!(
        vm.eval(&format!("(import (rnrs)) {code}"))
            .unwrap_err()
            .kind,
        ErrorKind::Resource
    );
    assert_eq!(run(&mut Vm::default(), code), "16000001");
    assert_eq!(run(&mut vm, "(+ 40 2)"), "42");
}

#[test]
fn standalone_readers_charge_large_exact_literals_before_parsing() {
    use parrot_scheme_rust::{DatumReader, read};
    let source = "#e1e9999999";
    let limits = Limits::default();
    assert_eq!(read(source, &limits).unwrap_err().kind, ErrorKind::Resource);
    let mut reader = DatumReader::new("standalone.ss", source, limits).unwrap();
    assert_eq!(reader.read_all().unwrap_err().kind, ErrorKind::Resource);
}
