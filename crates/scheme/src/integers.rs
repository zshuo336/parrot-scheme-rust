use crate::{Error, ErrorKind, Number, Result, heap::Value, primitives::Action, vm::Vm};
use alloc::{vec, vec::Vec};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

pub(crate) const NAMES: &[&str] = &[
    "fixnum?",
    "fixnum-width",
    "least-fixnum",
    "greatest-fixnum",
    "fx=?",
    "fx<?",
    "fx>?",
    "fx<=?",
    "fx>=?",
    "fxzero?",
    "fxpositive?",
    "fxnegative?",
    "fxodd?",
    "fxeven?",
    "fxmin",
    "fxmax",
    "fx+",
    "fx-",
    "fx*",
    "fxdiv",
    "fxmod",
    "fxdiv0",
    "fxmod0",
    "fxdiv-and-mod",
    "fxdiv0-and-mod0",
    "fx+/carry",
    "fx-/carry",
    "fx*/carry",
    "fxnot",
    "fxand",
    "fxior",
    "fxxor",
    "fxif",
    "fxbit-count",
    "fxlength",
    "fxfirst-bit-set",
    "fxbit-set?",
    "fxcopy-bit",
    "fxbit-field",
    "fxcopy-bit-field",
    "fxrotate-bit-field",
    "fxreverse-bit-field",
    "fxarithmetic-shift",
    "fxarithmetic-shift-left",
    "fxarithmetic-shift-right",
    "bitwise-not",
    "bitwise-and",
    "bitwise-ior",
    "bitwise-xor",
    "bitwise-if",
    "bitwise-bit-count",
    "bitwise-length",
    "bitwise-first-bit-set",
    "bitwise-bit-set?",
    "bitwise-copy-bit",
    "bitwise-bit-field",
    "bitwise-copy-bit-field",
    "bitwise-rotate-bit-field",
    "bitwise-reverse-bit-field",
    "bitwise-arithmetic-shift",
    "bitwise-arithmetic-shift-left",
    "bitwise-arithmetic-shift-right",
    "exact-integer-sqrt",
];
const LEAST: i128 = -(1i128 << 60);
const GREATEST: i128 = (1i128 << 60) - 1;
fn error(kind: ErrorKind, message: &str) -> Error {
    Error::new(kind, message)
}
fn arity(args: &[Value], min: usize, max: usize) -> Result<()> {
    if (min..=max).contains(&args.len()) {
        Ok(())
    } else {
        Err(error(
            ErrorKind::Arity,
            "Integer operation argument count mismatch",
        ))
    }
}
fn fixnum(n: &BigInt) -> bool {
    n.to_i128().is_some_and(|n| (LEAST..=GREATEST).contains(&n))
}
fn bounded(n: BigInt, fixed: bool) -> Result<BigInt> {
    if fixed && !fixnum(&n) {
        Err(error(
            ErrorKind::Unsupported,
            "Fixnum result outside supported range",
        ))
    } else {
        Ok(n)
    }
}
fn wrapped(n: BigInt) -> BigInt {
    let modulus = BigInt::one() << 61usize;
    let bits = n & (&modulus - 1);
    if bits >= BigInt::from(1i128 << 60) {
        bits - modulus
    } else {
        bits
    }
}
fn index(n: &BigInt, fixed: bool, limit: u64) -> Result<usize> {
    if n.is_negative() {
        return Err(error(
            ErrorKind::Assertion,
            "Expected nonnegative bit index",
        ));
    }
    if fixed && n >= &BigInt::from(61) {
        return Err(error(
            ErrorKind::Assertion,
            "Fixnum bit index outside width",
        ));
    }
    n.to_usize()
        .filter(|i| (*i as u64) <= limit.min(65536))
        .ok_or_else(|| error(ErrorKind::Resource, "Bit index limit exceeded"))
}
fn bit_length(n: &BigInt) -> u64 {
    if n.is_negative() {
        (!n).bits()
    } else {
        n.bits()
    }
}
fn nonnegative_index(n: &BigInt) -> Result<()> {
    if n.is_negative() {
        Err(error(ErrorKind::Assertion, "Expected nonnegative bit index"))
    } else {
        Ok(())
    }
}
fn bounded_index(n: &BigInt, limit: u64) -> Result<usize> {
    n.to_usize()
        .filter(|i| (*i as u64) <= limit.min(65536))
        .ok_or_else(|| error(ErrorKind::Unsupported, "Bit operation exceeds exact number limit"))
}
fn high_bits(n: &BigInt, start: &BigInt) -> BigInt {
    if start >= &BigInt::from(bit_length(n)) {
        BigInt::from(if n.is_negative() { -1 } else { 0 })
    } else {
        n >> start.to_usize().expect("index below stored integer width")
    }
}
fn low_bits(n: BigInt, width: &BigInt, limit: u64) -> Result<BigInt> {
    if !n.is_negative() && width >= &BigInt::from(n.bits()) {
        return Ok(n);
    }
    Ok(n & ((BigInt::one() << bounded_index(width, limit)?) - 1))
}
fn copy_field(n: &BigInt, start: &BigInt, width: &BigInt, from: BigInt, limit: u64) -> Result<BigInt> {
    let changed = low_bits(high_bits(n, start) ^ from, width, limit)?;
    if changed.is_zero() {
        Ok(n.clone())
    } else {
        Ok(n ^ (changed << bounded_index(start, limit)?))
    }
}
// Unbounded indices are classified before converting them to allocation sizes.
fn unbounded_bits(op: &str, ns: &[BigInt], limit: u64) -> Result<BigInt> {
    nonnegative_index(&ns[1])?;
    let n = &ns[0];
    if op == "copy-bit" {
        if ns[2] != BigInt::zero() && ns[2] != BigInt::one() {
            return Err(error(ErrorKind::Assertion, "Expected bit zero or one"));
        }
        let previous = high_bits(n, &ns[1]).bit(0);
        if previous == !ns[2].is_zero() {
            return Ok(n.clone());
        }
        let mut out = n.clone();
        out.set_bit(bounded_index(&ns[1], limit)? as u64, !ns[2].is_zero());
        return Ok(out);
    }
    nonnegative_index(&ns[2])?;
    let start = &ns[1];
    let width = &ns[2] - start;
    if width.is_negative() {
        return Err(error(ErrorKind::Assertion, "Invalid bit field"));
    }
    if op == "bit-field" {
        return low_bits(high_bits(n, start), &width, limit);
    }
    if op == "copy-bit-field" {
        return copy_field(n, start, &width, ns[3].clone(), limit);
    }
    if op == "rotate-bit-field" {
        nonnegative_index(&ns[3])?;
    }
    if width.is_zero() {
        return Ok(n.clone());
    }
    let upper = high_bits(n, start);
    if upper.is_zero() || upper == BigInt::from(-1) {
        return Ok(n.clone());
    }
    let count = if op == "rotate-bit-field" {
        let count = &ns[3] % &width;
        if count.is_zero() {
            return Ok(n.clone());
        }
        count
    } else {
        BigInt::zero()
    };
    let size = bounded_index(&width, limit)?;
    let mask = (BigInt::one() << size) - 1;
    let bits = upper & &mask;
    let updated = if op == "rotate-bit-field" {
        let rotate = count.to_usize().expect("rotation below bounded width");
        ((&bits << rotate) | (&bits >> (size - rotate))) & &mask
    } else {
        let mut reversed = BigInt::zero();
        for i in 0..size {
            if bits.bit(i as u64) {
                reversed.set_bit((size - 1 - i) as u64, true);
            }
        }
        reversed
    };
    copy_field(n, start, &width, updated, limit)
}
fn result(vm: &mut Vm, n: BigInt, fixed: bool) -> Result<Value> {
    vm.num(Number::Exact(BigRational::from_integer(bounded(n, fixed)?)))
}
pub(crate) fn call(vm: &mut Vm, name: &str, args: Vec<Value>) -> Result<Action> {
    let fixed = name.starts_with("fx");
    if matches!(name, "fixnum-width" | "least-fixnum" | "greatest-fixnum") {
        arity(&args, 0, 0)?;
        return Ok(Action::Return(vec![result(
            vm,
            BigInt::from(match name {
                "fixnum-width" => 61,
                "least-fixnum" => LEAST,
                _ => GREATEST,
            }),
            false,
        )?]));
    }
    if name == "fixnum?" {
        arity(&args, 1, 1)?;
        return Ok(Action::Return(vec![Value::Boolean(
            vm.number(&args[0])
                .and_then(|n| n.as_integer())
                .is_ok_and(|n| fixnum(&n)),
        )]));
    }
    let op = if fixed {
        &name[2..]
    } else {
        name.strip_prefix("bitwise-").unwrap_or(name)
    };
    let (min, max) = match op {
        "and" | "ior" | "xor" => (0, usize::MAX),
        "=?" | "<?" | ">?" | "<=?" | ">=?" => (2, usize::MAX),
        "min" | "max" => (1, usize::MAX),
        "-" => (1, 2),
        "not" | "zero?" | "positive?" | "negative?" | "odd?" | "even?" | "bit-count" | "length"
        | "first-bit-set" | "exact-integer-sqrt" => (1, 1),
        "if" | "copy-bit" | "bit-field" | "reverse-bit-field" | "+/carry" | "-/carry"
        | "*/carry" => (3, 3),
        "copy-bit-field" | "rotate-bit-field" => (4, 4),
        _ => (2, 2),
    };
    arity(&args, min, max)?;
    let ns = args
        .iter()
        .map(|v| {
            let n = vm.number(v).and_then(|n| n.as_integer());
            if fixed {
                n.map_err(|_| error(ErrorKind::Assertion, "Expected fixnum"))
                    .and_then(|n| {
                        if fixnum(&n) {
                            Ok(n)
                        } else {
                            Err(error(ErrorKind::Assertion, "Expected fixnum"))
                        }
                    })
            } else {
                n
            }
        })
        .collect::<Result<Vec<_>>>()?;
    if !fixed {
        if op == "bit-set?" {
            nonnegative_index(&ns[1])?;
            return Ok(Action::Return(vec![Value::Boolean(high_bits(&ns[0], &ns[1]).bit(0))]));
        }
        if matches!(op, "copy-bit" | "bit-field" | "copy-bit-field" | "rotate-bit-field" | "reverse-bit-field") {
            let n = unbounded_bits(op, &ns, vm.limits.number_bits)?;
            return Ok(Action::Return(vec![result(vm, n, false)?]));
        }
    }
    let boolean = match op {
        "=?" | "<?" | ">?" | "<=?" | ">=?" => Some(ns.windows(2).all(|p| match op {
            "=?" => p[0] == p[1],
            "<?" => p[0] < p[1],
            ">?" => p[0] > p[1],
            "<=?" => p[0] <= p[1],
            _ => p[0] >= p[1],
        })),
        "zero?" => Some(ns[0].is_zero()),
        "positive?" => Some(ns[0].is_positive()),
        "negative?" => Some(ns[0].is_negative()),
        "odd?" => Some(ns[0].bit(0)),
        "even?" => Some(!ns[0].bit(0)),
        "bit-set?" => Some(ns[0].bit(index(&ns[1], fixed, vm.limits.number_bits)? as u64)),
        _ => None,
    };
    if let Some(b) = boolean {
        return Ok(Action::Return(vec![Value::Boolean(b)]));
    }
    let n = match op {
        "+" => &ns[0] + &ns[1],
        "-" => {
            if ns.len() == 1 {
                -&ns[0]
            } else {
                &ns[0] - &ns[1]
            }
        }
        "*" => &ns[0] * &ns[1],
        "min" => ns.iter().min().unwrap().clone(),
        "max" => ns.iter().max().unwrap().clone(),
        "div" | "mod" | "div0" | "mod0" | "div-and-mod" | "div0-and-mod0" => {
            let a = &ns[0];
            let b = &ns[1];
            if b.is_zero() {
                return Err(error(ErrorKind::Assertion, "Integer division by zero"));
            }
            let mut q = a / b;
            let mut r = a - b * &q;
            if r.is_negative() {
                r += b.abs();
                q -= b.signum();
            }
            if op.contains('0') && (&r << 1usize) >= b.abs() {
                r -= b.abs();
                q += b.signum();
            }
            if op.ends_with("and-mod") || op.ends_with("and-mod0") {
                return Ok(Action::Return(vec![
                    result(vm, q, true)?,
                    result(vm, r, true)?,
                ]));
            }
            if op.starts_with("div") { q } else { r }
        }
        "+/carry" | "-/carry" | "*/carry" => {
            let total = match op {
                "+/carry" => &ns[0] + &ns[1] + &ns[2],
                "-/carry" => &ns[0] - &ns[1] - &ns[2],
                _ => &ns[0] * &ns[1] + &ns[2],
            };
            let low = wrapped(total.clone());
            let high = (total - &low) / (BigInt::one() << 61usize);
            return Ok(Action::Return(vec![
                result(vm, low, true)?,
                result(vm, high, true)?,
            ]));
        }
        "not" => !&ns[0],
        "and" | "ior" | "xor" => ns.iter().fold(
            if op == "and" {
                BigInt::from(-1)
            } else {
                BigInt::zero()
            },
            |a, b| match op {
                "and" => a & b,
                "ior" => a | b,
                _ => a ^ b,
            },
        ),
        "if" => (&ns[0] & &ns[1]) | (!&ns[0] & &ns[2]),
        "length" => BigInt::from(bit_length(&ns[0])),
        "first-bit-set" => ns[0]
            .trailing_zeros()
            .map(BigInt::from)
            .unwrap_or_else(|| BigInt::from(-1)),
        "bit-count" => {
            let negative = ns[0].is_negative();
            let n = if negative { !&ns[0] } else { ns[0].clone() };
            let count = n
                .to_u32_digits()
                .1
                .iter()
                .map(|v| v.count_ones() as u64)
                .sum::<u64>();
            if negative {
                -BigInt::from(count) - 1
            } else {
                BigInt::from(count)
            }
        }
        "copy-bit" => {
            if ns[2] != BigInt::zero() && ns[2] != BigInt::one() {
                return Err(error(ErrorKind::Assertion, "Expected bit zero or one"));
            }
            let mut n = ns[0].clone();
            n.set_bit(
                index(&ns[1], fixed, vm.limits.number_bits)? as u64,
                !ns[2].is_zero(),
            );
            if fixed { wrapped(n) } else { n }
        }
        "bit-field" | "copy-bit-field" | "rotate-bit-field" | "reverse-bit-field" => {
            let start = index(&ns[1], fixed, vm.limits.number_bits)?;
            let end = index(&ns[2], fixed, vm.limits.number_bits)?;
            let width = end
                .checked_sub(start)
                .ok_or_else(|| error(ErrorKind::Assertion, "Invalid bit field"))?;
            let mask = (BigInt::one() << width) - 1;
            let mut bits = (&ns[0] >> start) & &mask;
            if op == "bit-field" {
                bits
            } else {
                if op == "copy-bit-field" {
                    bits = &ns[3] & &mask;
                } else if op == "rotate-bit-field" {
                    let mut count = index(&ns[3], fixed, vm.limits.number_bits)?;
                    if fixed && count >= width {
                        return Err(error(
                            ErrorKind::Assertion,
                            "Rotation must be less than field width",
                        ));
                    }
                    if width > 0 {
                        count %= width;
                        bits = ((&bits << count) | (&bits >> (width - count))) & &mask;
                    }
                } else {
                    let mut reverse = BigInt::zero();
                    for i in 0..width {
                        if bits.bit(i as u64) {
                            reverse.set_bit((width - 1 - i) as u64, true);
                        }
                    }
                    bits = reverse;
                }
                let n = (&ns[0] & !(&mask << start)) | (bits << start);
                if fixed { wrapped(n) } else { n }
            }
        }
        "arithmetic-shift" | "arithmetic-shift-left" | "arithmetic-shift-right" => {
            if op != "arithmetic-shift" && ns[1].is_negative() {
                return Err(error(ErrorKind::Assertion, "Expected nonnegative shift"));
            }
            if fixed && ns[1].abs() >= BigInt::from(61) {
                return Err(error(ErrorKind::Assertion, "Fixnum shift outside width"));
            }
            let shift = if op.ends_with("right") {
                -&ns[1]
            } else {
                ns[1].clone()
            };
            if shift.is_negative() && -&shift >= BigInt::from(bit_length(&ns[0])) {
                BigInt::from(if ns[0].is_negative() { -1 } else { 0 })
            } else if ns[0].is_zero() {
                BigInt::zero()
            } else {
                let amount = bounded_index(&shift.abs(), vm.limits.number_bits)?;
                if shift.is_negative() {
                    &ns[0] >> amount
                } else {
                    if ns[0].bits().saturating_add(amount as u64) > vm.limits.number_bits {
                        return Err(error(ErrorKind::Unsupported, "Shift result limit exceeded"));
                    }
                    &ns[0] << amount
                }
            }
        }
        "exact-integer-sqrt" => {
            if ns[0].is_negative() {
                return Err(error(
                    ErrorKind::Assertion,
                    "Expected nonnegative exact integer",
                ));
            }
            let root = ns[0].sqrt();
            let remainder = &ns[0] - &root * &root;
            return Ok(Action::Return(vec![
                result(vm, root, false)?,
                result(vm, remainder, false)?,
            ]));
        }
        _ => return Err(error(ErrorKind::Unsupported, "Unknown integer operation")),
    };
    Ok(Action::Return(vec![result(vm, n, fixed)?]))
}
