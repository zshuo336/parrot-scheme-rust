use crate::{Number, Vm, heap::Value, primitives::Action};
use alloc::{format, vec, vec::Vec};
use num_bigint::{BigInt, Sign};
use num_traits::{One, Signed, Zero};

pub(super) struct Random(u64);
impl Random {
    pub(super) fn new(seed: u64) -> Self {
        Self((seed ^ 0x5deece66d) & ((1 << 48) - 1))
    }
    fn next(&mut self, bits: u32) -> u32 {
        self.0 = self.0.wrapping_mul(0x5deece66d).wrapping_add(11) & ((1 << 48) - 1);
        (self.0 >> (48 - bits)) as u32
    }
    pub(super) fn bound(&mut self, bound: u32) -> u32 {
        if bound.is_power_of_two() {
            return ((bound as u64 * self.next(31) as u64) >> 31) as u32;
        }
        loop {
            let bits = self.next(31);
            let value = bits % bound;
            if (bits as u64 - value as u64 + (bound - 1) as u64) < (1 << 31) {
                return value;
            }
        }
    }
    pub(super) fn integer(&mut self, bits: usize) -> BigInt {
        let mut bytes = vec![0; bits.div_ceil(8)];
        for chunk in bytes.chunks_mut(4) {
            let mut random = self.next(32);
            for byte in chunk {
                *byte = random as u8;
                random >>= 8;
            }
        }
        if bits % 8 != 0 {
            bytes[0] &= (1 << (bits % 8)) - 1;
        }
        BigInt::from_bytes_be(Sign::Plus, &bytes)
    }
}
fn call(vm: &mut Vm, name: &str, numbers: &[BigInt]) -> Vec<Value> {
    if vm.heap.live > 25000 {
        vm.collect_garbage();
    }
    let args = numbers
        .iter()
        .map(|n| {
            vm.num(Number::Exact(num_rational::BigRational::from_integer(
                n.clone(),
            )))
        })
        .collect::<crate::Result<Vec<_>>>()
        .unwrap();
    match crate::integers::call(vm, name, args).unwrap() {
        Action::Return(values) => values,
        _ => panic!("unexpected action"),
    }
}
fn integer(vm: &mut Vm, name: &str, numbers: &[BigInt]) -> BigInt {
    let values = call(vm, name, numbers);
    assert_eq!(values.len(), 1);
    vm.number(&values[0]).unwrap().as_integer().unwrap()
}
fn bit(number: &BigInt, position: usize) -> bool {
    let negative = number.is_negative();
    let text = if negative {
        -number - BigInt::one()
    } else {
        number.clone()
    }
    .to_str_radix(2);
    let digit = text.as_bytes().iter().rev().nth(position) == Some(&b'1');
    negative != digit
}
#[test]
fn wide_permutations_are_limited_by_the_significant_result() {
    let mut vm = Vm::default();
    let width = BigInt::one() << 100usize;
    let distance = BigInt::from(2);
    let rotate = "bitwise-rotate-bit-field";
    for positive in [1, 3, 8, 29].map(BigInt::from) {
        let shifted = &positive << 2usize;
        for (n, expected) in [(positive.clone(), shifted.clone()), (!positive, !shifted)] {
            let rotated = integer(
                &mut vm,
                rotate,
                &[n.clone(), 0.into(), width.clone(), distance.clone()],
            );
            assert_eq!(rotated, expected);
            assert_eq!(
                integer(
                    &mut vm,
                    rotate,
                    &[rotated, 0.into(), width.clone(), &width - &distance]
                ),
                n
            );
        }
    }
    let upper = BigInt::one() << 65535usize;
    for (n, expected) in [
        (distance.clone(), upper.clone()),
        (!&distance, !&upper),
        (upper, distance),
    ] {
        assert_eq!(
            integer(
                &mut vm,
                "bitwise-reverse-bit-field",
                &[n, 0.into(), 65537.into()]
            ),
            expected
        );
    }
    let source = "(guard (c ((implementation-restriction-violation? c) 'restriction)) (bitwise-reverse-bit-field 3 0 (expt 2 64)))";
    assert_eq!(vm.eval(source).unwrap().values, ["restriction"]);
}
fn truth(a: &BigInt, b: &BigInt, c: &BigInt, op: &str) -> BigInt {
    let mut text = Vec::with_capacity(512);
    for i in (0..512).rev() {
        let (x, y, z) = (bit(a, i), bit(b, i), bit(c, i));
        let value = match op {
            "not" => !x,
            "and" => x && y,
            "ior" => x || y,
            "xor" => x != y,
            _ => {
                if x {
                    y
                } else {
                    z
                }
            }
        };
        text.push(if value { b'1' } else { b'0' });
    }
    let result = BigInt::parse_bytes(&text, 2).unwrap();
    if text[0] == b'1' {
        result - (BigInt::one() << 512usize)
    } else {
        result
    }
}
fn rejected(vm: &mut Vm, expression: &str) {
    let source = format!(
        "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) {expression} #f)"
    );
    assert_eq!(vm.eval(&source).unwrap().values, ["#t"], "{expression}");
}
#[test]
fn arbitrary_precision_logic_matches_boolean_truth_tables() {
    let mut vm = Vm::default();
    let mut random = Random::new(641183);
    for i in 0..160 {
        let (mut a, mut b, mut c) = (
            random.integer(257),
            random.integer(257),
            random.integer(257),
        );
        if i % 2 == 0 {
            a = -a;
        }
        if i % 3 == 0 {
            b = -b;
        }
        if i % 5 == 0 {
            c = -c;
        }
        for op in ["not", "and", "ior", "xor", "if"] {
            let operands = match op {
                "not" => vec![a.clone()],
                "if" => vec![a.clone(), b.clone(), c.clone()],
                _ => vec![a.clone(), b.clone()],
            };
            assert_eq!(
                integer(&mut vm, &format!("bitwise-{op}"), &operands),
                truth(&a, &b, &c, op)
            );
        }
    }
    for (op, n) in [("and", -1), ("ior", 0), ("xor", 0)] {
        assert_eq!(
            integer(&mut vm, &format!("bitwise-{op}"), &[]),
            BigInt::from(n)
        );
    }
}
#[test]
fn population_length_and_first_bit_match_text_model() {
    let mut vm = Vm::default();
    let mut random = Random::new(149251);
    for i in 0..400 {
        let mut n = if i == 0 {
            BigInt::zero()
        } else {
            random.integer(i % 257 + 1)
        };
        if i % 2 == 0 {
            n = -n;
        }
        let text = if n.is_negative() {
            -&n - BigInt::one()
        } else {
            n.clone()
        }
        .to_str_radix(2);
        let count = text.bytes().filter(|c| *c == b'1').count() as i64;
        let population = if n.is_negative() { -1 - count } else { count };
        assert_eq!(
            integer(&mut vm, "bitwise-bit-count", &[n.clone()]),
            BigInt::from(population)
        );
        assert_eq!(
            integer(&mut vm, "bitwise-length", &[n.clone()]),
            BigInt::from(if text == "0" { 0 } else { text.len() })
        );
        let first = if n.is_zero() {
            -1
        } else {
            (0..).find(|p| bit(&n, *p)).unwrap() as i64
        };
        assert_eq!(
            integer(&mut vm, "bitwise-first-bit-set", &[n]),
            BigInt::from(first)
        );
    }
}
fn copy(mut n: i64, start: u32, end: u32, from: i64) -> i64 {
    for i in start..end {
        if from & (1 << (i - start)) == 0 {
            n &= !(1 << i);
        } else {
            n |= 1 << i;
        }
    }
    n
}
#[test]
fn fields_copies_rotations_and_reversals_match_bit_arrays() {
    let mut vm = Vm::default();
    let mut random = Random::new(798431);
    for _ in 0..700 {
        let (n, from) = (
            random.bound(131072) as i64 - 65536,
            random.bound(131072) as i64 - 65536,
        );
        let start = random.bound(20);
        let end = start + random.bound(25 - start);
        let width = end - start;
        let count = random.bound(200000);
        let (mut field, mut rotate, mut reverse) = (0i64, 0i64, 0i64);
        for i in start..end {
            if n & (1 << i) != 0 {
                field |= 1 << (i - start);
            }
        }
        for position in 0..width {
            if field & (1 << position) != 0 {
                rotate |= 1 << ((position + count % width) % width);
                reverse |= 1 << (width - position - 1);
            }
        }
        let a = [BigInt::from(n), BigInt::from(start), BigInt::from(end)];
        for (op, extra, expected) in [
            ("bitwise-bit-field", None, field),
            (
                "bitwise-copy-bit-field",
                Some(from),
                copy(n, start, end, from),
            ),
            (
                "bitwise-rotate-bit-field",
                Some(count as i64),
                copy(n, start, end, rotate),
            ),
            (
                "bitwise-reverse-bit-field",
                None,
                copy(n, start, end, reverse),
            ),
        ] {
            let mut args = a.to_vec();
            if let Some(value) = extra {
                args.push(value.into());
            }
            assert_eq!(integer(&mut vm, op, &args), BigInt::from(expected));
        }
        assert_eq!(
            call(&mut vm, "bitwise-bit-set?", &a[..2]),
            [Value::Boolean(n & (1 << start) != 0)]
        );
        for value in 0..2 {
            let expected = if value == 0 {
                n & !(1 << start)
            } else {
                n | (1 << start)
            };
            assert_eq!(
                integer(
                    &mut vm,
                    "bitwise-copy-bit",
                    &[a[0].clone(), a[1].clone(), value.into()]
                ),
                BigInt::from(expected)
            );
        }
    }
}
#[test]
fn huge_indexes_and_all_signed_shift_counts() {
    let mut vm = Vm::default();
    for index in [
        65537.into(),
        BigInt::one() << 100usize,
        BigInt::one() << 4096usize,
    ] {
        for n in [0, 1, 42, -1, -42] {
            assert_eq!(
                call(&mut vm, "bitwise-bit-set?", &[n.into(), index.clone()]),
                [Value::Boolean(n < 0)]
            );
        }
    }
    for n in [-65536i64, -1, 0, 1, 65535] {
        for shift in -20i64..=20 {
            let expected = if shift < 0 { n >> -shift } else { n << shift };
            assert_eq!(
                integer(
                    &mut vm,
                    "bitwise-arithmetic-shift",
                    &[n.into(), shift.into()]
                ),
                BigInt::from(expected)
            );
        }
        for shift in 0u32..=20 {
            for (name, expected) in [
                ("bitwise-arithmetic-shift-left", n << shift),
                ("bitwise-arithmetic-shift-right", n >> shift),
            ] {
                assert_eq!(
                    integer(&mut vm, name, &[n.into(), shift.into()]),
                    BigInt::from(expected)
                );
            }
        }
        for shift in [BigInt::one() << 100usize, BigInt::one() << 4096usize] {
            assert_eq!(
                integer(
                    &mut vm,
                    "bitwise-arithmetic-shift-right",
                    &[n.into(), shift.clone()]
                ),
                BigInt::from(if n < 0 { -1 } else { 0 })
            );
            for name in ["bitwise-arithmetic-shift", "bitwise-arithmetic-shift-left"] {
                assert_eq!(
                    integer(&mut vm, name, &[BigInt::zero(), shift.clone()]),
                    BigInt::zero()
                );
            }
        }
    }
}
#[test]
fn all_seventeen_call_shapes_validate_each_operand() {
    let rows = [
        ("not", 1, Some(1)),
        ("and", 0, None),
        ("ior", 0, None),
        ("xor", 0, None),
        ("if", 3, Some(3)),
        ("bit-count", 1, Some(1)),
        ("length", 1, Some(1)),
        ("first-bit-set", 1, Some(1)),
        ("bit-set?", 2, Some(2)),
        ("copy-bit", 3, Some(3)),
        ("bit-field", 3, Some(3)),
        ("copy-bit-field", 4, Some(4)),
        ("arithmetic-shift", 2, Some(2)),
        ("arithmetic-shift-left", 2, Some(2)),
        ("arithmetic-shift-right", 2, Some(2)),
        ("rotate-bit-field", 4, Some(4)),
        ("reverse-bit-field", 3, Some(3)),
    ];
    assert_eq!(
        crate::integers::NAMES
            .iter()
            .filter(|n| n.starts_with("bitwise-"))
            .count(),
        17
    );
    let mut vm = Vm::default();
    for (suffix, min, max) in rows {
        let name = format!("bitwise-{suffix}");
        if min > 0 {
            rejected(
                &mut vm,
                &format!("({name} {})", vec!["0"; min - 1].join(" ")),
            );
        }
        if let Some(max) = max {
            rejected(
                &mut vm,
                &format!("({name} {})", vec!["0"; max + 1].join(" ")),
            );
        }
        let count = max.map_or(min.max(3), |_| min);
        for position in 0..count {
            for invalid in ["#f", "1.0", "1/2", "1+1i"] {
                let mut args = vec!["0"; count];
                args[position] = invalid;
                rejected(&mut vm, &format!("({name} {})", args.join(" ")));
            }
        }
    }
}
#[test]
fn malformed_ranges_and_zero_width_still_validate_all_operands() {
    let mut vm = Vm::default();
    for source in [
        "(bitwise-bit-set? 1 -1)",
        "(bitwise-copy-bit 1 -1 0)",
        "(bitwise-copy-bit 1 0 2)",
        "(bitwise-bit-field 1 -1 0)",
        "(bitwise-bit-field 1 1 0)",
        "(bitwise-copy-bit-field 1 0 -1 0)",
        "(bitwise-reverse-bit-field 1 2 1)",
        "(bitwise-rotate-bit-field 1 0 1 -1)",
        "(bitwise-arithmetic-shift-left 1 -1)",
        "(bitwise-arithmetic-shift-right 1 -1)",
        "(bitwise-bit-field #f 0 0)",
        "(bitwise-copy-bit-field 42 0 0 #f)",
        "(bitwise-rotate-bit-field #f 0 0 0)",
        "(bitwise-rotate-bit-field 42 0 0 -1)",
        "(bitwise-rotate-bit-field 42 0 0 1.0)",
        "(bitwise-reverse-bit-field #f 0 0)",
    ] {
        rejected(&mut vm, source);
    }
}
