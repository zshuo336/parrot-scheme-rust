use parrot_scheme_rust::{Datum, Limits, Number, Vm, read};

#[test]
fn signed_division_matches_all_2240_integer_oracle_rows_and_number_types() {
    let mut rows = String::new();
    for n in -17..=17 {
        for d in -8..=8 {
            if d == 0 {
                continue;
            }
            for mode in 0..4 {
                rows.push_str(&format!(
                    "({n}{} {d}{}) ",
                    if mode & 1 == 0 { "" } else { ".0" },
                    if mode & 2 == 0 { "" } else { ".0" }
                ));
            }
        }
    }
    let result = Vm::default().eval(&format!("(import (rnrs) (rnrs r5rs)) (map (lambda (p) (let ((a (car p)) (b (cadr p))) (vector (quotient a b) (remainder a b) (modulo a b)))) '({rows}))")).unwrap();
    let mut datums = read(&result.values[0], &Limits::default()).unwrap();
    assert_eq!(datums.len(), 1);
    let Datum::List(items, tail) = datums.remove(0) else {
        panic!("expected proper list");
    };
    assert!(tail.is_none());
    assert_eq!(items.len(), 2240);
    let mut remaining = items.into_iter();
    let mut count = 0;
    for n in -17i32..=17 {
        for d in -8i32..=8 {
            if d == 0 {
                continue;
            }
            for mode in 0..4 {
                let Datum::Vector(actual) = remaining.next().unwrap() else {
                    panic!("expected vector");
                };
                assert_eq!(actual.len(), 3);
                let remainder = n % d;
                let modulo = if remainder == 0 || remainder.signum() == d.signum() {
                    remainder
                } else {
                    remainder + d
                };
                for (actual, expected) in actual.iter().zip([n / d, remainder, modulo]) {
                    match actual {
                        Datum::Number(Number::Exact(value)) if mode == 0 => assert_eq!(
                            value,
                            &num_rational::BigRational::from_integer(expected.into())
                        ),
                        Datum::Number(Number::Inexact(value)) if mode != 0 => assert_eq!(
                            value.to_bits(),
                            (expected as f64).to_bits(),
                            "n={n},d={d},mode={mode}"
                        ),
                        value => panic!("wrong result type at n={n},d={d},mode={mode}: {value:?}"),
                    }
                }
                count += 1;
            }
        }
    }
    assert_eq!(count, 2240);
    assert!(remaining.next().is_none());
}
