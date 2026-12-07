use parrot_scheme_rust::Vm;

fn main() {
    let result = Vm::default()
        .eval_named(
            "embedded.ss",
            r#"(import (rnrs)) (list (+ 40 2) (string-foldcase "Stra\xDF;e") (complex? (sin 1+2i)))"#,
        )
        .unwrap();
    assert!(result.output.is_empty());
    let [value] = result.values.as_slice() else {
        panic!("expected a single Scheme value")
    };
    println!("{value}");
}
