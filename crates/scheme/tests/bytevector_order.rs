use parrot_scheme_rust::Vm;

#[test]
fn field_validation_matches_the_public_jvm_and_recovers_after_errors() {
    let mut vm = Vm::default();
    for line in include_str!("fixtures/bytevector-order.tsv").lines() {
        let (expected, program) = line.split_once('\t').unwrap();
        let result = vm.eval(&format!("(import (rnrs)) {program}"));
        if let Some(value) = expected.strip_prefix("value=") {
            assert_eq!(result.unwrap().values, [value], "{program}");
        } else {
            assert_eq!(result.unwrap_err().kind.code(), expected, "{program}");
            assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
        }
    }
}
