use parrot_scheme_rust::Vm;

fn main() {
    let mut vm = Vm::default();
    vm.add_library_source_named(
        "invoice.sls",
        "(library (invoice) (export total) (import (rnrs)) (define (total prices) (apply + prices)))",
    )
    .unwrap();
    let invoice = vm
        .eval_named(
            "invoice.ss",
            r#"(import (rnrs) (invoice)) (display "invoice") (values (total '(19 23)) 'accepted)"#,
        )
        .unwrap();
    assert_eq!(invoice.output, "invoice");
    assert_eq!(invoice.values, ["42", "accepted"]);

    let error = vm
        .eval_named("invalid.ss", "(import (rnrs)) (assert #f)")
        .unwrap_err();
    assert!(error.condition.is_some());
    assert_eq!(error.span.unwrap().name, "invalid.ss");
    let recovered = vm
        .eval_named("next.ss", "(import (rnrs) (invoice)) (total '(35 7))")
        .unwrap();
    assert_eq!(recovered.values, ["42"]);
    println!("嵌入验证通过");
}
