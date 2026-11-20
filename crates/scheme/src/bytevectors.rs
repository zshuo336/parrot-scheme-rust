use crate::{
    Error, ErrorKind, Number, Result,
    heap::{Object, Value},
    vm::{Bundle, Vm},
};
use alloc::{string::String, vec, vec::Vec};
use num_bigint::{BigInt, Sign};
use num_traits::{One, ToPrimitive};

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
fn bytes(vm: &Vm, value: &Value) -> Result<Vec<u8>> {
    match vm.heap.get(value)? {
        Object::Bytevector(bytes, _) => Ok(bytes.clone()),
        _ => Err(error(ErrorKind::Type, "Expected bytevector")),
    }
}
fn write_bytes(vm: &mut Vm, target: &Value, bytes: Vec<u8>) -> Result<()> {
    if !matches!(vm.heap.get(target)?, Object::Bytevector(_, true)) {
        return Err(error(
            ErrorKind::Assertion,
            "Cannot mutate literal bytevector",
        ));
    }
    vm.heap.replace(target, Object::Bytevector(bytes, true))
}
fn little(value: &Value) -> Result<bool> {
    match value {
        Value::Symbol(name) if name == "little" => Ok(true),
        Value::Symbol(name) if name == "big" => Ok(false),
        Value::Symbol(_) => Err(error(ErrorKind::Assertion, "Unknown endianness")),
        _ => Err(error(ErrorKind::Type, "Expected endianness symbol")),
    }
}
fn index(vm: &Vm, value: &Value, max: usize) -> Result<usize> {
    vm.number(value)?.as_index(max)
}
fn size(vm: &Vm, value: &Value) -> Result<usize> {
    let n = index(vm, value, usize::MAX)?;
    if n == 0 {
        Err(error(
            ErrorKind::Assertion,
            "Integer field size must be positive",
        ))
    } else if n > 8192 {
        Err(error(
            ErrorKind::Resource,
            "Integer field size limit exceeded",
        ))
    } else {
        Ok(n)
    }
}
fn range(bytes: &[u8], offset: usize, count: usize) -> Result<()> {
    if offset > bytes.len() || count > bytes.len() - offset {
        Err(error(ErrorKind::Range, "Bytevector range outside bounds"))
    } else {
        Ok(())
    }
}
fn integer(bytes: &[u8], offset: usize, size: usize, little: bool, signed: bool) -> Result<BigInt> {
    range(bytes, offset, size)?;
    let bytes = &bytes[offset..offset + size];
    Ok(match (little, signed) {
        (true, true) => BigInt::from_signed_bytes_le(bytes),
        (false, true) => BigInt::from_signed_bytes_be(bytes),
        (true, false) => BigInt::from_bytes_le(Sign::Plus, bytes),
        (false, false) => BigInt::from_bytes_be(Sign::Plus, bytes),
    })
}
fn put_integer(
    bytes: &mut [u8],
    offset: usize,
    size: usize,
    little: bool,
    signed: bool,
    number: BigInt,
) -> Result<()> {
    range(bytes, offset, size)?;
    let bound = BigInt::one() << (size * 8 - usize::from(signed));
    let min = if signed { -&bound } else { BigInt::from(0) };
    if number < min || number >= bound {
        return Err(error(
            ErrorKind::Assertion,
            "Integer outside bytevector field range",
        ));
    }
    let mut number = number;
    for i in 0..size {
        bytes[offset + if little { i } else { size - 1 - i }] =
            (&number & BigInt::from(255)).to_u8().unwrap();
        number >>= 8;
    }
    Ok(())
}
pub(crate) fn call(vm: &mut Vm, name: &str, args: Bundle) -> Result<Value> {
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
    if name == "bytevector=?" {
        arity(&args, 2, 2)?;
        return Ok(Value::Boolean(bytes(vm, &args[0])? == bytes(vm, &args[1])?));
    }
    if name == "bytevector-copy!" {
        arity(&args, 5, 5)?;
        let source = bytes(vm, &args[0])?;
        let mut target = bytes(vm, &args[2])?;
        let from = index(vm, &args[1], source.len())?;
        let to = index(vm, &args[3], target.len())?;
        let count = index(vm, &args[4], usize::MAX)?;
        range(&source, from, count)?;
        range(&target, to, count)?;
        target[to..to + count].copy_from_slice(&source[from..from + count]);
        write_bytes(vm, &args[2], target)?;
        return Ok(Value::Unspecified);
    }
    if name.contains("utf") {
        return utf(vm, name, args);
    }
    if name.ends_with("int-list") || name.ends_with("int-list->bytevector") {
        arity(&args, 3, 3)?;
        let le = little(&args[1])?;
        let count = size(vm, &args[2])?;
        let signed = name.contains("sint");
        if name.starts_with("bytevector->") {
            let source = bytes(vm, &args[0])?;
            if source.len() % count != 0 {
                return Err(error(ErrorKind::Assertion, "Incomplete integer field"));
            }
            let mut values = Vec::new();
            for offset in (0..source.len()).step_by(count) {
                values.push(
                    vm.num(Number::Exact(num_rational::BigRational::from_integer(
                        integer(&source, offset, count, le, signed)?,
                    )))?,
                );
            }
            return vm.list(&values, Value::Nil, true);
        }
        let values = vm.elements(&args[0])?;
        let length = values
            .len()
            .checked_mul(count)
            .filter(|n| *n <= 1_048_576 && *n <= vm.limits.heap_bytes)
            .ok_or_else(|| error(ErrorKind::Resource, "Bytevector size limit exceeded"))?;
        let mut target = vec![0; length];
        for (i, value) in values.iter().enumerate() {
            put_integer(
                &mut target,
                i * count,
                count,
                le,
                signed,
                vm.number(value)?.as_integer()?,
            )?;
        }
        return vm.heap.alloc(Object::Bytevector(target, true));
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
    let mut source = bytes(vm, &args[0])?;
    let offset = index(vm, &args[1], source.len())?;
    let count = if generic {
        size(vm, &args[base - 1 + usize::from(write)])?
    } else {
        count
    };
    if native && offset % count != 0 {
        return Err(error(ErrorKind::Assertion, "Unaligned native field"));
    }
    let le = if native {
        cfg!(target_endian = "little")
    } else if count == 1 && !generic {
        false
    } else {
        little(&args[2 + usize::from(write)])?
    };
    let signed = stem.starts_with('s');
    if write {
        let n = if ieee {
            let n = vm.number(&args[2])?.as_f64();
            BigInt::from(if count == 4 {
                (n as f32).to_bits() as u64
            } else {
                n.to_bits()
            })
        } else {
            vm.number(&args[2])?.as_integer()?
        };
        put_integer(&mut source, offset, count, le, signed, n)?;
        write_bytes(vm, &args[0], source)?;
        Ok(Value::Unspecified)
    } else {
        let n = integer(&source, offset, count, le, signed)?;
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
fn utf(vm: &mut Vm, name: &str, args: Bundle) -> Result<Value> {
    let encoding = name.starts_with("string->");
    let width = if name.contains("utf8") {
        8
    } else if name.contains("utf16") {
        16
    } else {
        32
    };
    arity(
        &args,
        if encoding || width == 8 { 1 } else { 2 },
        if width == 8 {
            1
        } else if encoding {
            2
        } else {
            3
        },
    )?;
    let mut le = args.get(1).map(little).transpose()?.unwrap_or(false);
    if encoding {
        let Object::String(chars, _) = vm.heap.get(&args[0])? else {
            return Err(error(ErrorKind::Type, "Expected string"));
        };
        let mut output = Vec::new();
        for &c in chars {
            match width {
                8 => {
                    let mut buffer = [0; 4];
                    output.extend_from_slice(c.encode_utf8(&mut buffer).as_bytes());
                }
                16 => {
                    let mut buffer = [0; 2];
                    for &unit in c.encode_utf16(&mut buffer).iter() {
                        output.extend_from_slice(&if le {
                            unit.to_le_bytes()
                        } else {
                            unit.to_be_bytes()
                        });
                    }
                }
                _ => output.extend_from_slice(&if le {
                    (c as u32).to_le_bytes()
                } else {
                    (c as u32).to_be_bytes()
                }),
            }
        }
        return vm.heap.alloc(Object::Bytevector(output, true));
    }
    let source = bytes(vm, &args[0])?;
    if width == 8 {
        return vm.heap.alloc(Object::String(
            String::from_utf8_lossy(&source).chars().collect(),
            true,
        ));
    }
    let mandatory = args.get(2).is_some_and(|v| !matches!(v, Value::Boolean(false)));
    let count = width / 8;
    let mut start = 0;
    if !mandatory && source.len() >= count {
        let bom = integer(&source, 0, count, false, false)?.to_u32().unwrap();
        if bom == 0xfeff {
            le = false;
            start = count;
        } else if bom == if width == 16 { 0xfffe } else { 0xfffe0000 } {
            le = true;
            start = count;
        }
    }
    let mut chars = Vec::new();
    if width == 16 {
        let units = source[start..].chunks_exact(2).map(|b| {
            if le {
                u16::from_le_bytes([b[0], b[1]])
            } else {
                u16::from_be_bytes([b[0], b[1]])
            }
        });
        chars.extend(
            core::char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)),
        );
    } else {
        for b in source[start..].chunks_exact(4) {
            let cp = if le {
                u32::from_le_bytes(b.try_into().unwrap())
            } else {
                u32::from_be_bytes(b.try_into().unwrap())
            };
            chars.push(char::from_u32(cp).unwrap_or(char::REPLACEMENT_CHARACTER));
        }
    }
    if (source.len() - start) % count != 0 {
        chars.push(char::REPLACEMENT_CHARACTER);
    }
    vm.heap.alloc(Object::String(chars, true))
}
