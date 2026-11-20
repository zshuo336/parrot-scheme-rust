use parrot_scheme_rust::{Datum, Limits, Vm, read};
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]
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
}
