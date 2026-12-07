use crate::{
    ErrorKind, Number, ResourceLimits, Vm, heap::Value, primitives::Action,
    resources::ResourceBudget,
};
use alloc::{vec, vec::Vec};
use num_bigint::BigInt;
use num_rational::BigRational;

fn wide() -> Number {
    Number::Exact(BigRational::new((BigInt::from(1u8) << 10000) + 1, 3.into()))
}

fn prepare(values: Vec<Number>, allocation: u64, work: u64) -> (Vm, Vec<Value>) {
    let mut vm = Vm::default();
    let args = values.into_iter().map(|n| vm.num(n).unwrap()).collect();
    vm.attach_budget(Some(
        ResourceBudget::new(ResourceLimits {
            allocation_bytes: allocation,
            source_bytes: 0,
            snapshot_bytes: 0,
            work_units: work,
        })
        .unwrap(),
    ));
    (vm, args)
}

fn reject(name: &str, values: Vec<Number>, allocation: u64, work: u64, domain: &str) {
    let (mut vm, args) = prepare(values, allocation, work);
    let result = crate::primitives::call(&mut vm, name, args);
    let error = result
        .err()
        .unwrap_or_else(|| panic!("{name} bypassed {domain} budget"));
    assert_eq!(error.kind, ErrorKind::Resource, "{name}: {error}");
    assert!(error.message.contains(domain), "{name}: {error}");
    assert!(vm.resources().allocation_bytes <= allocation);
    assert!(vm.resources().work_units <= work);
    assert_eq!(vm.eval("42").unwrap().values, ["42"]);
}

#[test]
fn numeric_relations_reserve_foreign_workspace_before_comparing() {
    for name in ["=", "<", ">", "<=", ">=", "min", "max"] {
        reject(
            name,
            vec![wide(), wide()],
            8192,
            1_000_000_000,
            "Allocation",
        );
    }
}

#[test]
fn numeric_relations_consume_work_and_preserve_recovery() {
    for name in ["=", "<", ">", "<=", ">=", "min", "max"] {
        reject(name, vec![wide(), wide()], 32 << 20, 1, "Work");
    }
}

#[test]
fn numeric_sign_and_absolute_value_cannot_bypass_comparison_budget() {
    for name in ["positive?", "negative?", "abs"] {
        reject(name, vec![wide()], 32 << 20, 1, "Work");
    }
}

#[test]
fn exact_rounding_reserves_workspace_and_work() {
    for name in ["floor", "ceiling", "truncate", "round"] {
        reject(name, vec![wide()], 8192, 1_000_000_000, "Allocation");
        reject(name, vec![wide()], 32 << 20, 1, "Work");
    }
}

#[test]
fn euclidean_division_reserves_workspace_and_work() {
    for name in ["div", "mod", "div0", "mod0", "div-and-mod", "div0-and-mod0"] {
        reject(
            name,
            vec![wide(), Number::integer(3)],
            8192,
            1_000_000_000,
            "Allocation",
        );
        reject(name, vec![wide(), Number::integer(3)], 32 << 20, 1, "Work");
    }
}

#[test]
fn legacy_integer_division_reserves_workspace_and_work() {
    let integer = || Number::Exact(BigRational::from_integer((BigInt::from(1u8) << 10000) + 1));
    for name in ["quotient", "remainder", "modulo"] {
        reject(
            name,
            vec![integer(), Number::integer(3)],
            8192,
            1_000_000_000,
            "Allocation",
        );
        reject(
            name,
            vec![integer(), Number::integer(3)],
            32 << 20,
            1,
            "Work",
        );
    }
}

#[test]
fn gcd_and_lcm_reserve_workspace_and_work() {
    let integer = || Number::Exact(BigRational::from_integer((BigInt::from(1u8) << 10000) + 1));
    for name in ["gcd", "lcm"] {
        reject(
            name,
            vec![integer(), Number::integer(3)],
            8192,
            1_000_000_000,
            "Allocation",
        );
        reject(
            name,
            vec![integer(), Number::integer(3)],
            32 << 20,
            1,
            "Work",
        );
    }
}

#[test]
fn numeric_foreign_algorithms_check_cancellation_before_charging() {
    for name in [
        "<",
        "=",
        "min",
        "max",
        "positive?",
        "negative?",
        "abs",
        "floor",
        "ceiling",
        "truncate",
        "round",
        "div",
        "mod",
        "div0",
        "mod0",
        "div-and-mod",
        "div0-and-mod0",
        "quotient",
        "remainder",
        "modulo",
        "gcd",
        "lcm",
    ] {
        let count = if matches!(
            name,
            "positive?" | "negative?" | "abs" | "floor" | "ceiling" | "truncate" | "round"
        ) {
            1
        } else {
            2
        };
        let (mut vm, args) = prepare(vec![Number::integer(42); count], 128, 1);
        vm.cancellation.cancel();
        let error = crate::primitives::call(&mut vm, name, args)
            .err()
            .unwrap_or_else(|| panic!("{name} ignored cancellation"));
        assert_eq!(error.kind, ErrorKind::Cancelled, "{name}: {error}");
        assert_eq!(vm.resources(), Default::default());
    }
}

#[test]
fn budgeted_numeric_algorithms_preserve_normal_values_and_domains() {
    for (source, expected) in [
        (
            "(list (= 1/2 0.5) (< 1/2 0.5) (= 1+2i 1+2i) (= 1+2i 1+3i) (= +nan.0 +nan.0))",
            "(#t #f #t #f #f)",
        ),
        (
            "(list (min 2 1.5) (max 2 1.5) (positive? 1/2) (negative? -1/2) (abs -3/2))",
            "(1.5 2.0 #t #t 3/2)",
        ),
        (
            "(list (floor -3/2) (ceiling -3/2) (truncate -3/2) (round 5/2) (round 7/2))",
            "(-2 -1 -1 2 4)",
        ),
        (
            "(call-with-values (lambda () (div-and-mod -17 3)) list)",
            "(-6 1)",
        ),
        (
            "(call-with-values (lambda () (div0-and-mod0 17 -3)) list)",
            "(-6 -1)",
        ),
        (
            "(list (quotient -17 3) (remainder -17 3) (modulo -17 3) (gcd 32 24) (lcm 32 24))",
            "(-5 -2 1 8 96)",
        ),
        (
            "(list (gcd) (lcm) (gcd 32.0 -24) (lcm 0 24))",
            "(0 1 8.0 0)",
        ),
        (
            "(guard (c ((assertion-violation? c) 'assertion)) (div 1 0))",
            "assertion",
        ),
    ] {
        assert_eq!(
            Vm::default().eval(source).unwrap().values,
            [expected],
            "{source}"
        );
    }
}

#[test]
fn relation_short_circuit_does_not_charge_unvisited_pairs() {
    let (mut vm, args) = prepare(
        vec![Number::integer(1), Number::integer(0), wide()],
        8192,
        100,
    );
    let Action::Return(values) = crate::primitives::call(&mut vm, "<", args).unwrap() else {
        panic!("expected boolean")
    };
    assert_eq!(values, [Value::Boolean(false)]);
}

#[test]
fn relation_short_circuit_borrows_unvisited_number_storage() {
    let (mut vm, args) = prepare(
        vec![Number::integer(1), Number::integer(0), wide()],
        64,
        100,
    );
    let Action::Return(values) = crate::primitives::call(&mut vm, "<", args).unwrap() else {
        panic!("expected boolean")
    };
    assert_eq!(values, [Value::Boolean(false)]);
    assert_eq!(vm.resources().allocation_bytes, 32);
    assert_eq!(vm.resources().work_units, 4);
}

#[test]
fn relations_still_validate_every_operand_before_short_circuiting() {
    for name in ["=", "<", ">", "<=", ">="] {
        let (mut vm, mut args) = prepare(vec![Number::integer(1), Number::integer(0)], 64, 100);
        args.push(Value::Boolean(false));
        let error = crate::primitives::call(&mut vm, name, args).err().unwrap();
        let expected = if name == "=" {
            ErrorKind::Assertion
        } else {
            ErrorKind::Type
        };
        assert_eq!(error.kind, expected, "{name}");
        assert_eq!(vm.resources(), Default::default());
    }
    let complex = Number::rectangular(Number::integer(0), Number::integer(1)).unwrap();
    let (mut vm, args) = prepare(
        vec![Number::integer(1), Number::integer(0), complex],
        64,
        100,
    );
    let error = crate::primitives::call(&mut vm, "<", args).err().unwrap();
    assert_eq!(error.kind, ErrorKind::Type);
    assert_eq!(vm.resources(), Default::default());
}

#[test]
fn mixed_subnormal_comparison_reserves_exact_float_workspace() {
    for values in [
        vec![Number::integer(0), Number::Inexact(f64::from_bits(1))],
        vec![Number::Inexact(f64::from_bits(1)), Number::integer(0)],
    ] {
        reject("<", values, 1024, 1_000_000, "Allocation");
    }
}

#[test]
fn complex_equality_checks_the_imaginary_component_budget() {
    let complex = || Number::Complex(alloc::boxed::Box::new((Number::integer(1), wide())));
    reject(
        "=",
        vec![complex(), complex()],
        8192,
        1_000_000_000,
        "Allocation",
    );
}

#[test]
fn gcd_euclidean_iterations_accumulate_work() {
    for name in ["gcd", "lcm"] {
        reject(
            name,
            vec![Number::integer(121393), Number::integer(196418)],
            1 << 20,
            64,
            "Work",
        );
    }
}

#[test]
fn gcd_observes_cancellation_inside_the_euclidean_loop() {
    use core::sync::atomic::Ordering;
    for name in ["gcd", "lcm"] {
        let (mut vm, args) = prepare(
            vec![Number::integer(121393), Number::integer(196418)],
            1 << 20,
            1_000_000,
        );
        let (token, polls) = crate::Cancellation::after_polls(12);
        vm.cancellation = token;
        let error = crate::primitives::call(&mut vm, name, args).err().unwrap();
        assert_eq!(error.kind, ErrorKind::Cancelled);
        assert_eq!(polls.0.load(Ordering::SeqCst), 12);
        assert!(vm.resources().work_units > 0);
    }
}

#[test]
fn invalid_numeric_domains_keep_their_existing_conditions() {
    for source in [
        "(guard (c ((assertion-violation? c) 'assertion)) (< 0 +nan.0 'bad))",
        "(guard (c ((assertion-violation? c) 'assertion)) (min 0 +nan.0 'bad))",
        "(guard (c ((assertion-violation? c) 'assertion)) (gcd 1/2 3))",
        "(guard (c ((assertion-violation? c) 'assertion)) (quotient 1 0))",
        "(guard (c ((assertion-violation? c) 'assertion)) (div0 1 0))",
    ] {
        let mut vm = Vm::default();
        assert_eq!(vm.eval(source).unwrap().values, ["assertion"], "{source}");
        assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    }
}
