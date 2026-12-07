use parrot_scheme_rust::{Datum, Limits, Number, ResourceLimits, Vm, read};
use proptest::prelude::*;

fn datums() -> impl Strategy<Value = Datum> {
    let leaf = prop_oneof![
        any::<bool>().prop_map(Datum::Boolean),
        any::<char>().prop_map(Datum::Character),
        any::<i64>().prop_map(|n| Datum::Number(Number::integer(n))),
        prop::collection::vec(any::<char>(), 0..32)
            .prop_map(|chars| Datum::String(chars.into_iter().collect())),
        "[a-zA-Z][a-zA-Z0-9_-]{0,15}".prop_map(Datum::Symbol),
        prop::collection::vec(any::<u8>(), 0..32).prop_map(Datum::Bytevector),
    ];
    leaf.prop_recursive(6, 256, 8, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..8).prop_map(Datum::list),
            prop::collection::vec(inner.clone(), 0..8).prop_map(Datum::Vector),
            (prop::collection::vec(inner, 1..8), any::<i64>()).prop_map(|(values, tail)| {
                Datum::List(values, Some(Box::new(Datum::Number(Number::integer(tail)))))
            }),
        ]
    })
}

proptest! {
    #![proptest_config(ProptestConfig::default())]
    #[test]
    fn integer_arithmetic_matches_exact_reference(a in -1_000_000i64..1_000_000,b in -1_000_000i64..1_000_000){
        let source=format!("(list (+ {a} {b}) (- {a} {b}) (* {a} {b}))");
        let actual=Vm::default().eval(&source).unwrap();
        prop_assert_eq!(&actual.values, &vec![format!("({} {} {})",a+b,a-b,a*b)]);
    }
    #[test]
    fn string_external_representation_roundtrips(chars in prop::collection::vec(any::<char>(),0..128)){
        let value=Datum::String(chars.into_iter().collect());
        prop_assert_eq!(read(&value.write(),&Limits::default()).unwrap(),vec![value]);
    }
    #[test]
    fn reader_rejects_or_accepts_without_panicking(chars in prop::collection::vec(any::<char>(),0..256)){
        let source:String=chars.into_iter().collect();
        let _=read(&source,&Limits{syntax_depth:32,syntax_nodes:1000,source_bytes:4096,..Limits::default()});
    }
    #[test]
    fn rational_cancellation_preserves_exactness(a in -1_000_000i64..1_000_000,b in 1i64..1_000_000){
        let source=format!("(* (/ {a} {b}) {b})");
        prop_assert_eq!(Vm::default().eval(&source).unwrap().values,vec![a.to_string()]);
    }
    #[test]
    fn recursive_datum_external_representation_roundtrips(value in datums()) {
        prop_assert_eq!(read(&value.write(), &Limits::default()).unwrap(), vec![value]);
    }
    #[test]
    fn mixed_syntax_compile_and_execute_terminates_under_explicit_limits(
        tokens in prop::collection::vec(prop::sample::select(vec![
            "(", ")", "[", "]", "'", "`", ",", ",@", "#(", "#vu8(", ".",
            "lambda", "if", "let", "letrec", "begin", "define", "set!", "quote",
            "syntax-rules", "syntax-case", "let-syntax", "values", "call/cc", "guard",
            "x", "0", "1/2", "#t", "#f", "\"text\"", "#\\space", "...", "_",
        ]), 0..64)
    ) {
        let source = tokens.join(" ");
        let mut vm = Vm::new(Limits {
            syntax_depth: 32, syntax_nodes: 2048, source_bytes: 4096,
            instructions: 20000, output_bytes: 4096,
            resources: ResourceLimits {
                allocation_bytes: 4 << 20, source_bytes: 4096,
                snapshot_bytes: 1 << 20, work_units: 100000,
            },
            ..Default::default()
        }).unwrap();
        let _ = vm.eval(&source);
    }
}
