#[path = "integer_list_bytes.rs"]
mod integer_list_bytes;
#[path = "utf_conversion.rs"]
mod utf_conversion;
pub(crate) use integer_list_bytes::IntegerListBytes;
pub(crate) use utf_conversion::UtfConversion;
#[cfg(test)]
#[path = "utf_slice_tests.rs"]
mod utf_slice_tests;

use crate::{
    Error, ErrorKind, Number, Result,
    heap::{Object, Value},
    native_work::PendingWork,
    primitives::{Action, collection_index},
    vm::{Bundle, Vm},
};
use alloc::vec::Vec;
use num_bigint::{BigInt, Sign};
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{ToPrimitive, Zero};

pub(crate) const NAMES: &[&str] = &[
    "native-endianness",
    "bytevector=?",
    "bytevector-copy!",
    "bytevector-s8-ref",
    "bytevector-s8-set!",
    "bytevector-u16-ref",
    "bytevector-u16-set!",
    "bytevector-u16-native-ref",
    "bytevector-u16-native-set!",
    "bytevector-s16-ref",
    "bytevector-s16-set!",
    "bytevector-s16-native-ref",
    "bytevector-s16-native-set!",
    "bytevector-u32-ref",
    "bytevector-u32-set!",
    "bytevector-u32-native-ref",
    "bytevector-u32-native-set!",
    "bytevector-s32-ref",
    "bytevector-s32-set!",
    "bytevector-s32-native-ref",
    "bytevector-s32-native-set!",
    "bytevector-u64-ref",
    "bytevector-u64-set!",
    "bytevector-u64-native-ref",
    "bytevector-u64-native-set!",
    "bytevector-s64-ref",
    "bytevector-s64-set!",
    "bytevector-s64-native-ref",
    "bytevector-s64-native-set!",
    "bytevector-uint-ref",
    "bytevector-uint-set!",
    "bytevector-sint-ref",
    "bytevector-sint-set!",
    "bytevector->uint-list",
    "bytevector->sint-list",
    "uint-list->bytevector",
    "sint-list->bytevector",
    "bytevector-ieee-single-ref",
    "bytevector-ieee-single-set!",
    "bytevector-ieee-single-native-ref",
    "bytevector-ieee-single-native-set!",
    "bytevector-ieee-double-ref",
    "bytevector-ieee-double-set!",
    "bytevector-ieee-double-native-ref",
    "bytevector-ieee-double-native-set!",
    "string->utf8",
    "utf8->string",
    "string->utf16",
    "utf16->string",
    "string->utf32",
    "utf32->string",
];
fn error(kind: ErrorKind, message: &str) -> Error {
    Error::new(kind, message)
}

fn exact_single_bits(value: &BigRational) -> u32 {
    let n = value.numer().magnitude();
    let d = value.denom().magnitude();
    let sign = u32::from(value.numer().sign() == Sign::Minus) << 31;
    let estimate = i128::from(n.bits()) - i128::from(d.bits());
    if n.is_zero() || estimate < -150 {
        return sign;
    }
    if estimate > 128 {
        return sign | f32::INFINITY.to_bits();
    }
    let estimate = estimate as i32;
    let below_power = if estimate >= 0 {
        n < &(d << estimate as usize)
    } else {
        &(n << (-estimate) as usize) < d
    };
    let exponent = estimate - i32::from(below_power);
    if exponent > 127 {
        return sign | f32::INFINITY.to_bits();
    }
    // Subnormals share the spacing of the lowest normal binade.
    let binade = exponent.max(-126);
    let shift = binade - 23;
    let scaled_denominator;
    let (quotient, remainder, divisor) = if shift > 0 {
        scaled_denominator = d << shift as usize;
        let (q, r) = n.div_rem(&scaled_denominator);
        (q, r, &scaled_denominator)
    } else {
        let (q, r) = (n << (-shift) as usize).div_rem(d);
        (q, r, d)
    };
    let significand = quotient
        .to_u32()
        .expect("binary32 significand fits in 24 bits");
    let twice_remainder = remainder << 1usize;
    let round_up =
        &twice_remainder > divisor || (&twice_remainder == divisor && significand & 1 != 0);
    // Addition carries into the next exponent, including infinity at the top boundary.
    let magnitude = (((binade + 126) as u32) << 23) + significand + u32::from(round_up);
    sign | magnitude
}
fn arity(args: &[Value], min: usize, max: usize) -> Result<()> {
    if (min..=max).contains(&args.len()) {
        Ok(())
    } else {
        Err(error(
            ErrorKind::Arity,
            "Bytevector procedure arity mismatch",
        ))
    }
}
fn bytevector<'a>(vm: &'a Vm, value: &Value) -> Result<&'a Vec<u8>> {
    match vm.heap.get(value)? {
        Object::Bytevector(bytes, _) => Ok(bytes),
        _ => Err(error(ErrorKind::Type, "Expected bytevector")),
    }
}
fn little(value: &Value) -> Result<bool> {
    match value {
        Value::Symbol(name) if name.as_ref() == "little" => Ok(true),
        Value::Symbol(name) if name.as_ref() == "big" => Ok(false),
        Value::Symbol(_) => Err(error(ErrorKind::Assertion, "Unknown endianness")),
        _ => Err(error(ErrorKind::Type, "Expected endianness symbol")),
    }
}
fn size(vm: &Vm, value: &Value) -> Result<usize> {
    let width = vm.number_ref(value)?.integer_ref()?;
    if width.sign() != Sign::Plus {
        return Err(error(
            ErrorKind::Assertion,
            "Integer field size must be positive",
        ));
    }
    width
        .to_usize()
        .filter(|n| *n <= 8192)
        .ok_or_else(|| error(ErrorKind::Restriction, "Integer field size limit exceeded"))
}
fn range(bytes: &[u8], offset: usize, count: usize) -> Result<()> {
    if offset > bytes.len() || count > bytes.len() - offset {
        Err(error(ErrorKind::Range, "Bytevector range outside bounds"))
    } else {
        Ok(())
    }
}
pub(crate) fn integer(
    bytes: &[u8],
    offset: usize,
    size: usize,
    little: bool,
    signed: bool,
) -> Result<BigInt> {
    range(bytes, offset, size)?;
    let bytes = &bytes[offset..offset + size];
    Ok(match (little, signed) {
        (true, true) => BigInt::from_signed_bytes_le(bytes),
        (false, true) => BigInt::from_signed_bytes_be(bytes),
        (true, false) => BigInt::from_bytes_le(Sign::Plus, bytes),
        (false, false) => BigInt::from_bytes_be(Sign::Plus, bytes),
    })
}
fn check_integer(number: &BigInt, size: usize, signed: bool) -> Result<()> {
    let bits = (size * 8 - usize::from(signed)) as u64;
    let negative = number.sign() == Sign::Minus;
    // -2^bits is the only signed value with one extra magnitude bit.
    let minimum =
        signed && negative && number.bits() == bits + 1 && number.trailing_zeros() == Some(bits);
    if (!signed && negative) || (number.bits() > bits && !minimum) {
        return Err(error(
            ErrorKind::Assertion,
            "Integer outside bytevector field range",
        ));
    }
    Ok(())
}
fn put_integer(bytes: &mut [u8], little: bool, number: &BigInt) {
    let negative = number.sign() == Sign::Minus;
    let mut carry = negative;
    let mut digits = number.iter_u32_digits();
    let mut word = 0u32;
    for i in 0..bytes.len() {
        if i % 4 == 0 {
            word = digits.next().unwrap_or(0);
            if negative {
                (word, carry) = (!word).overflowing_add(u32::from(carry));
            }
        }
        bytes[if little { i } else { bytes.len() - 1 - i }] = word as u8;
        word >>= 8;
    }
}

pub(crate) struct BytevectorEqual {
    inputs: [Value; 2],
    at: usize,
}

impl BytevectorEqual {
    const BLOCK: usize = 256;

    fn start(vm: &Vm, args: Bundle) -> Result<Action> {
        arity(&args, 2, 2)?;
        let left = bytevector(vm, &args[0])?;
        let right = bytevector(vm, &args[1])?;
        if left.len() != right.len() || left.is_empty() {
            return Action::return_values([Value::Boolean(left.len() == right.len())]);
        }
        let mut work = Self {
            inputs: [args[0].clone(), args[1].clone()],
            at: 0,
        };
        if left.len() > Self::BLOCK && vm.is_running() {
            return Ok(Action::Work(PendingWork::BytevectorEqual(work)));
        }
        loop {
            if let Some(value) = work.advance(vm)? {
                return Action::return_values([value]);
            }
        }
    }

    pub(crate) fn roots(&self, roots: &mut impl crate::gc_work::TraceSink<Value>) {
        roots.extend_from_slice(&self.inputs);
    }

    pub(crate) fn advance(&mut self, vm: &Vm) -> Result<Option<Value>> {
        let left = bytevector(vm, &self.inputs[0])?;
        let right = bytevector(vm, &self.inputs[1])?;
        let count = (left.len() - self.at).min(Self::BLOCK);
        vm.charge_work(count as u64)?;
        let end = self.at + count;
        if left[self.at..end] != right[self.at..end] {
            return Ok(Some(Value::Boolean(false)));
        }
        self.at = end;
        Ok((end == left.len()).then_some(Value::Boolean(true)))
    }
}

pub(crate) fn call(vm: &mut Vm, name: &str, args: Bundle) -> Result<Action> {
    if name.contains("utf") {
        return UtfConversion::start(vm, name, args);
    }
    if name == "bytevector=?" {
        return BytevectorEqual::start(vm, args);
    }
    if matches!(name, "sint-list->bytevector" | "uint-list->bytevector") {
        arity(&args, 3, 3)?;
        return IntegerListBytes::start(vm, args, name == "sint-list->bytevector");
    }
    if matches!(name, "bytevector->sint-list" | "bytevector->uint-list") {
        use crate::primitives::sequence_list::{SequenceList, Source};
        arity(&args, 3, 3)?;
        bytevector(vm, &args[0])?;
        let little = little(&args[1])?;
        let width = size(vm, &args[2])?;
        let signed = name == "bytevector->sint-list";
        return SequenceList::start(
            vm,
            Source::IntegerFields {
                width,
                little,
                signed,
            },
            args[0].clone(),
        );
    }
    Action::return_values([value(vm, name, args)?])
}

fn value(vm: &mut Vm, name: &str, args: Bundle) -> Result<Value> {
    if name == "native-endianness" {
        arity(&args, 0, 0)?;
        return Ok(Value::Symbol(
            if cfg!(target_endian = "little") {
                "little"
            } else {
                "big"
            }
            .into(),
        ));
    }
    if name == "bytevector-copy!" {
        arity(&args, 5, 5)?;
        let source = bytevector(vm, &args[0])?;
        let target = bytevector(vm, &args[2])?;
        let from = collection_index(vm, &args[1])?;
        let to = collection_index(vm, &args[3])?;
        let count = collection_index(vm, &args[4])?;
        range(source, from, count)?;
        range(target, to, count)?;
        vm.heap.writable_bytes(&args[2])?;
        vm.charge_work(count as u64)?;
        vm.heap.copy_bytes(&args[0], from, &args[2], to, count)?;
        return Ok(Value::Unspecified);
    }
    let stem = name
        .strip_prefix("bytevector-")
        .ok_or_else(|| error(ErrorKind::State, "Invalid bytevector primitive"))?;
    let write = name.ends_with("-set!");
    let native = name.contains("-native-");
    let generic = stem.starts_with("uint-") || stem.starts_with("sint-");
    let ieee = stem.starts_with("ieee-");
    let count = if generic {
        0
    } else if stem.starts_with("ieee-single") {
        4
    } else if stem.starts_with("ieee-double") {
        8
    } else {
        let digits = stem[1..].split('-').next().unwrap();
        digits
            .parse::<usize>()
            .map_err(|_| error(ErrorKind::State, "Invalid bytevector field width"))?
            / 8
    };
    let base = if generic {
        4
    } else if native || count == 1 {
        2
    } else {
        3
    };
    arity(&args, base + usize::from(write), base + usize::from(write))?;
    // Generic fields take the bytevector first. Fixed-width fields check
    // their offset and native alignment before inspecting the object.
    if generic {
        bytevector(vm, &args[0])?;
    }
    let offset = collection_index(vm, &args[1])?;
    let count = if generic {
        size(vm, &args[base - 1 + usize::from(write)])?
    } else {
        count
    };
    if native && offset % count != 0 {
        return Err(error(ErrorKind::Assertion, "Unaligned native field"));
    }
    let float_bits = if ieee && write {
        let number = vm.number(&args[2])?;
        let n = number.real()?;
        Some(if count == 4 {
            u64::from(match n {
                Number::Exact(value) => exact_single_bits(value),
                _ => (n.as_f64() as f32).to_bits(),
            })
        } else {
            n.as_f64().to_bits()
        })
    } else {
        None
    };
    let source = bytevector(vm, &args[0])?;
    let le = if native {
        cfg!(target_endian = "little")
    } else if count == 1 && !generic {
        false
    } else {
        little(&args[2 + usize::from(write)])?
    };
    let signed = stem.starts_with('s');
    if write {
        let n = if let Some(bits) = float_bits {
            BigInt::from(bits)
        } else {
            vm.number(&args[2])?.into_integer()?
        };
        range(source, offset, count)?;
        check_integer(&n, count, signed)?;
        vm.heap.writable_bytes(&args[0])?;
        vm.charge_work(count as u64)?;
        let target = vm.heap.writable_bytes(&args[0])?;
        put_integer(&mut target[offset..offset + count], le, &n);
        Ok(Value::Unspecified)
    } else {
        range(source, offset, count)?;
        vm.charge_work(count as u64)?;
        let n = integer(source, offset, count, le, signed)?;
        let n = if ieee {
            let bits = n.to_u64().unwrap();
            Number::Inexact(if count == 4 {
                f32::from_bits(bits as u32) as f64
            } else {
                f64::from_bits(bits)
            })
        } else {
            Number::Exact(num_rational::BigRational::from_integer(n))
        };
        vm.num(n)
    }
}

#[cfg(test)]
mod field_tests {
    use super::*;

    #[test]
    fn exact_values_round_directly_to_binary32_on_both_sides_of_midpoints() {
        for exponent in 0..255i32 {
            let unit_exponent = exponent.max(1) - 150;
            for fraction in [0, 1, 0x7ffffe, 0x7fffff] {
                let lower = ((exponent as u32) << 23) | fraction;
                let significand = fraction + if exponent == 0 { 0 } else { 1 << 23 };
                let mid = BigInt::from(2 * significand + 1) << 69usize;
                for side in -1..=1 {
                    let n = (&mid + BigInt::from(side)) << (unit_exponent - 70).max(0) as usize;
                    let d = BigInt::from(1u8) << (70 - unit_exponent).max(0) as usize;
                    let value = BigRational::new(n, d);
                    let expected = lower + u32::from(side > 0 || (side == 0 && lower & 1 != 0));
                    assert_eq!(exact_single_bits(&value), expected);
                    assert_eq!(exact_single_bits(&-value), expected | (1 << 31));
                }
            }
        }
    }
    use crate::{ResourceLimits, resources::ResourceBudget};

    fn reach_equality(vm: &mut Vm, source: &str) {
        vm.start(source).unwrap();
        for _ in 0..200 {
            if vm
                .native_work
                .as_ref()
                .is_some_and(|w| w.name() == "bytevector=?")
            {
                return;
            }
            assert!(
                matches!(vm.run_slice(1).unwrap(), crate::RunState::Yielded),
                "bytevector=? completed without yielding"
            );
        }
        panic!("bytevector=? did not reach its first block");
    }

    #[test]
    fn long_equality_yields_between_blocks_and_keeps_temporary_inputs_alive() {
        let mut vm = Vm::default();
        reach_equality(
            &mut vm,
            "(bytevector=? (make-bytevector 513 21) (make-bytevector 513 21))",
        );
        for remaining in [true, true, false] {
            vm.try_collect_garbage().unwrap();
            let state = vm.run_slice(1).unwrap();
            assert_eq!(vm.native_work.is_some(), remaining);
            if let crate::RunState::Complete(result) = state {
                assert!(!remaining);
                assert_eq!(result.values, ["#t"]);
                return;
            }
        }
        loop {
            if let crate::RunState::Complete(result) = vm.run_slice(1).unwrap() {
                assert_eq!(result.values, ["#t"]);
                break;
            }
        }
    }

    #[test]
    fn cancelling_equality_preserves_the_destination_and_allows_retry() {
        let mut vm = Vm::default();
        vm.eval("(define answer 'pending)").unwrap();
        let program =
            "(set! answer (bytevector=? (make-bytevector 1025 0) (make-bytevector 1025 0)))";
        reach_equality(&mut vm, program);
        assert!(matches!(vm.run_slice(1).unwrap(), crate::RunState::Yielded));
        vm.cancel();
        assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
        assert!(vm.native_work.is_none());
        vm.try_collect_garbage().unwrap();
        assert_eq!(vm.eval("answer").unwrap().values, ["pending"]);
        vm.eval(program).unwrap();
        assert_eq!(vm.eval("answer").unwrap().values, ["#t"]);
    }

    #[test]
    fn equality_charges_only_blocks_examined_with_the_same_early_exit() {
        let mut vm = Vm::default();
        for (length, other_length, mismatch, work) in [
            (0, 0, None, 0),
            (3, 4, None, 0),
            (256, 256, None, 256),
            (513, 513, Some(0), 256),
            (513, 513, Some(255), 256),
            (513, 513, Some(256), 512),
            (513, 513, Some(512), 513),
            (513, 513, None, 513),
        ] {
            vm.attach_budget(None);
            let left = vm
                .heap
                .alloc(Object::Bytevector(vec![0; length], false))
                .unwrap();
            let mut bytes = vec![0; other_length];
            if let Some(index) = mismatch {
                bytes[index] = 1;
            }
            let right = vm.heap.alloc(Object::Bytevector(bytes, false)).unwrap();
            vm.attach_budget(Some(
                ResourceBudget::new(ResourceLimits::default()).unwrap(),
            ));
            let Action::Return(values) = call(&mut vm, "bytevector=?", vec![left, right]).unwrap()
            else {
                panic!("idle VM must complete directly")
            };
            assert!(
                matches!(&values[..], [Value::Boolean(b)] if *b == (length == other_length && mismatch.is_none()))
            );
            assert_eq!(vm.resources().work_units, work);
        }
    }
    use alloc::vec;

    #[test]
    fn signed_field_limits_and_sign_extension_match_bigint() {
        for size in [1, 2, 3, 4, 5, 8, 9, 16, 17, 8192] {
            for signed in [false, true] {
                let bound = BigInt::from(1) << (size * 8 - usize::from(signed));
                let min = if signed { -&bound } else { BigInt::from(0) };
                assert!(check_integer(&(&min - 1), size, signed).is_err());
                assert!(check_integer(&bound, size, signed).is_err());
                for number in [min.clone(), &min + 1, BigInt::from(0), &bound - 1] {
                    check_integer(&number, size, signed).unwrap();
                    for little in [true, false] {
                        let mut bytes = vec![0xa5; size];
                        put_integer(&mut bytes, little, &number);
                        assert_eq!(integer(&bytes, 0, size, little, signed).unwrap(), number);
                    }
                }
            }
        }
    }

    #[test]
    fn bytevector_admission_preserves_destination_on_work_failure() {
        let mut vm = Vm::default();
        let a = vm
            .heap
            .alloc(Object::Bytevector(vec![17; 128], true))
            .unwrap();
        let b = vm
            .heap
            .alloc(Object::Bytevector(vec![23; 128], true))
            .unwrap();
        let zero = vm.num(Number::integer(0)).unwrap();
        let n = vm.num(Number::integer(64)).unwrap();
        for (name, args) in [
            (
                "bytevector-copy!",
                vec![a.clone(), zero.clone(), b.clone(), zero.clone(), n.clone()],
            ),
            (
                "bytevector-uint-set!",
                vec![
                    b.clone(),
                    zero.clone(),
                    zero.clone(),
                    Value::Symbol("little".into()),
                    n.clone(),
                ],
            ),
            ("bytevector=?", vec![b.clone(), b.clone()]),
        ] {
            vm.attach_budget(Some(
                ResourceBudget::new(ResourceLimits {
                    work_units: 8,
                    allocation_bytes: 65_536,
                    source_bytes: 0,
                    snapshot_bytes: 0,
                })
                .unwrap(),
            ));
            assert_eq!(
                call(&mut vm, name, args).err().unwrap().kind,
                ErrorKind::Resource,
                "{name}"
            );
            assert_eq!(bytevector(&vm, &b).unwrap().as_slice(), &[23; 128]);
        }
        vm.attach_budget(None);
        call(
            &mut vm,
            "bytevector-copy!",
            vec![a, zero.clone(), b.clone(), zero, n],
        )
        .unwrap();
        let bytes = bytevector(&vm, &b).unwrap();
        assert_eq!(&bytes[..64], &[17; 64]);
        assert_eq!(&bytes[64..], &[23; 64]);
    }
}
