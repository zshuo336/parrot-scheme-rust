use num_bigint::BigUint;
use parrot_scheme_rust::{ErrorKind, Limits, ResourceLimits, Vm};

const PROGRAM: &str = "(import (rnrs)) (sin (bitwise-arithmetic-shift-left 1 140000))";

#[test]
fn both_sides_of_quarter_turn_fit_default_budget() {
    // MPFR's next 921 bits after the committed prefix of pi/2.
    let suffix = concat!(
        "10e1dc63b951c705ccc124fbcd97d41dc400342714acdd3371365793b1b5e6497869266f",
        "1299c7352d74cea89e67b7194c47e30ee84ef357f0db3483c5653cd548c9a962eb061cfe",
        "0bb242f2b4b07d64a25814925b674ffad2adfeb635dd35cc9af510e642c60da37169475c",
        "9f7dc6f53d4d552"
    );
    let prefix = BigUint::from_bytes_be(include_bytes!("../src/half-pi.bin"));
    let lower: BigUint = (prefix << 921u32) + BigUint::parse_bytes(suffix.as_bytes(), 16).unwrap();
    let mut vm = Vm::default();
    for (side, expected) in [0x3feec83402f05d3fu64, 0xbfa37cbfd0fa2c0a]
        .into_iter()
        .enumerate()
    {
        let literal = (&lower + side as u32).to_str_radix(16);
        let source = format!(
            "(import (rnrs)) (let ((r (bitwise-arithmetic-shift-left 1 134041))) (real-part (make-polar r (/ #x{literal} r))))"
        );
        let result = vm.eval(&source).unwrap();
        let actual: f64 = result.values[0].parse().unwrap();
        assert!(
            actual.to_bits().abs_diff(expected) <= 2,
            "side {side}: {actual} expected {}",
            f64::from_bits(expected)
        );
    }
}

#[test]
fn host_budget_can_stop_refinement_and_reuse_the_engine() {
    let mut vm = Vm::new(Limits {
        resources: ResourceLimits {
            allocation_bytes: 64 << 20,
            source_bytes: 1 << 20,
            snapshot_bytes: 0,
            work_units: 10_000_000,
        },
        ..Limits::default()
    })
    .unwrap();
    let error = vm.eval(PROGRAM).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Resource);
    assert!(error.message.contains("Work"), "{error:?}");
    assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
}
