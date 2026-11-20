use crate::{
    Error, ErrorKind, Number, Result,
    heap::{Object, Value},
    vm::Vm,
};
use alloc::{collections::BTreeMap, vec, vec::Vec};
use num_traits::ToPrimitive;

pub(crate) const NAMES: &[&str] = &[
    "hashtable?",
    "hashtable-size",
    "hashtable-copy",
    "hashtable-clear!",
    "hashtable-keys",
    "hashtable-mutable?",
    "hashtable-equivalence-function",
    "hashtable-hash-function",
    "equal-hash",
    "string-hash",
    "string-ci-hash",
    "symbol-hash",
];
pub(crate) const INTERNAL: &[&str] = &[
    "%make-table",
    "%table-info",
    "%table-check",
    "%table-set",
    "%table-delete",
    "%table-hash-code",
    "%table-entries",
];

#[derive(Clone, Debug)]
pub(crate) struct Table {
    hash: Value,
    equivalence: Value,
    mutable: bool,
    version: u64,
    entries: Vec<(Value, Value, Value)>,
}
impl Table {
    pub(crate) fn debug_entries(&self) -> &[(Value, Value, Value)] {
        &self.entries
    }
    pub fn bytes(&self) -> usize {
        self.entries.capacity() * core::mem::size_of::<(Value, Value, Value)>()
    }
    pub fn roots(&self, out: &mut Vec<Value>) {
        out.push(self.hash.clone());
        out.push(self.equivalence.clone());
        for (hash, key, value) in &self.entries {
            out.extend([hash.clone(), key.clone(), value.clone()]);
        }
    }
}
fn assertion(message: &str) -> Error {
    Error::new(ErrorKind::Assertion, message)
}
fn natural(vm: &Vm, v: &Value) -> Result<u64> {
    vm.number(v)?
        .as_integer()?
        .to_u64()
        .ok_or_else(|| assertion("Expected nonnegative integer"))
}
fn table(vm: &Vm, v: &Value) -> Result<Table> {
    match vm.heap.get(v)? {
        Object::Hashtable(t) => Ok(t.clone()),
        _ => Err(assertion("Expected hashtable")),
    }
}
fn check(t: &Table, version: u64) -> Result<()> {
    if t.version != version {
        Err(assertion(
            "Hashtable changed during callback or continuation reentry",
        ))
    } else {
        Ok(())
    }
}
fn write(t: &mut Table) -> Result<()> {
    if !t.mutable {
        return Err(assertion("Immutable hashtable"));
    }
    t.version = t
        .version
        .checked_add(1)
        .ok_or_else(|| Error::new(ErrorKind::Resource, "Hashtable version limit exceeded"))?;
    Ok(())
}
fn mix(a: u64, b: u64) -> u64 {
    (a ^ b).wrapping_mul(1099511628211)
}
fn text_hash(chars: impl Iterator<Item = char>) -> u64 {
    chars.fold(14695981039346656037, |h, c| mix(h, c as u64))
}

// Bounded unfolding makes the hash independent of graph sharing and cycle length.
fn structural(
    vm: &Vm,
    v: &Value,
    depth: u8,
    memo: &mut BTreeMap<(usize, u8), u64>,
    fuel: &mut usize,
) -> Result<u64> {
    if *fuel == 0 {
        return Err(Error::new(
            ErrorKind::Resource,
            "Structural hash traversal limit exceeded",
        ));
    }
    *fuel -= 1;
    if let Value::Object(id) = v {
        if let Some(hash) = memo.get(&(*id, depth)) {
            return Ok(*hash);
        }
        let hash = match vm.heap.get(v)? {
            Object::Number(n) => text_hash(n.write().chars()),
            Object::HostReference(reference) => reference.identity() as u64,
            Object::String(s, _) => text_hash(s.iter().copied()),
            Object::Bytevector(b, _) => b.iter().fold(17, |h, b| mix(h, *b as u64)),
            Object::Pair(a, b, _) => {
                if depth == 0 {
                    23
                } else {
                    mix(
                        structural(vm, a, depth - 1, memo, fuel)?,
                        structural(vm, b, depth - 1, memo, fuel)?,
                    )
                }
            }
            Object::Vector(xs, _) => {
                if depth == 0 {
                    29
                } else {
                    let mut h = 29;
                    for x in xs {
                        h = mix(h, structural(vm, x, depth - 1, memo, fuel)?);
                    }
                    h
                }
            }
            _ => *id as u64,
        };
        memo.insert((*id, depth), hash);
        Ok(hash)
    } else {
        Ok(match v {
            Value::Symbol(s) => text_hash(s.chars()),
            Value::Character(c) => *c as u64,
            Value::Boolean(b) => u64::from(*b),
            Value::Nil => 31,
            Value::Unspecified => 37,
            Value::Primitive(s) => text_hash(s.chars()),
            Value::Host(id) => *id as u64,
            Value::NativeHost(id) => (*id as u64).wrapping_add(0x10000),
            Value::Object(_) => unreachable!(),
        })
    }
}
pub(crate) fn call(vm: &mut Vm, name: &str, args: Vec<Value>) -> Result<Value> {
    let (min, max) = match name {
        "%make-table" => (3, 3),
        "%table-set" => (6, 6),
        "%table-delete" => (3, 3),
        "%table-check" => (3, 3),
        "hashtable-copy" | "hashtable-clear!" => (1, 2),
        _ => (1, 1),
    };
    if !(min..=max).contains(&args.len()) {
        return Err(Error::new(
            ErrorKind::Arity,
            "Hashtable argument count mismatch",
        ));
    }
    if name == "hashtable?" {
        return Ok(Value::Boolean(matches!(
            vm.heap.get(&args[0]),
            Ok(Object::Hashtable(_))
        )));
    }
    if name == "%table-hash-code" {
        let n = vm.number(&args[0])?.as_integer()?;
        if n.sign() == num_bigint::Sign::Minus {
            return Err(assertion("Hash procedure returned negative integer"));
        }
        return Ok(args[0].clone());
    }
    if matches!(
        name,
        "equal-hash" | "symbol-hash" | "string-hash" | "string-ci-hash"
    ) {
        let h = match name {
            "equal-hash" => structural(
                vm,
                &args[0],
                32,
                &mut BTreeMap::new(),
                &mut vm.limits.stack_values.clone(),
            )?,
            "symbol-hash" => {
                if let Value::Symbol(s) = &args[0] {
                    text_hash(s.chars())
                } else {
                    return Err(assertion("Expected symbol"));
                }
            }
            _ => {
                if let Object::String(s, _) = vm.heap.get(&args[0])? {
                    if name == "string-ci-hash" {
                        text_hash(crate::unicode::fold(s).into_iter())
                    } else {
                        text_hash(s.iter().copied())
                    }
                } else {
                    return Err(assertion("Expected string"));
                }
            }
        };
        return vm.num(Number::integer((h & ((1 << 60) - 1)) as i64));
    }
    if name == "%make-table" {
        if args[0] != Value::Boolean(false) {
            crate::primitives::check_procedure(vm, &args[0])?;
        }
        crate::primitives::check_procedure(vm, &args[1])?;
        natural(vm, &args[2])?;
        return vm.heap.alloc(Object::Hashtable(Table {
            hash: args[0].clone(),
            equivalence: args[1].clone(),
            mutable: true,
            version: 0,
            entries: Vec::new(),
        }));
    }
    let mut t = table(vm, &args[0])?;
    Ok(match name {
        "hashtable-size" => vm.num(Number::integer(t.entries.len() as i64))?,
        "hashtable-mutable?" => Value::Boolean(t.mutable),
        "hashtable-hash-function" => t.hash,
        "hashtable-equivalence-function" => t.equivalence,
        "hashtable-keys" => vm.heap.alloc(Object::Vector(
            t.entries.iter().map(|e| e.1.clone()).collect(),
            true,
        ))?,
        "%table-entries" => {
            let keys = vm.heap.alloc(Object::Vector(
                t.entries.iter().map(|e| e.1.clone()).collect(),
                true,
            ))?;
            let values = vm.heap.alloc(Object::Vector(
                t.entries.iter().map(|e| e.2.clone()).collect(),
                true,
            ))?;
            vm.heap.alloc(Object::Vector(vec![keys, values], true))?
        }
        "hashtable-copy" => {
            t.mutable = args.get(1).is_some_and(Value::truth);
            t.version = 0;
            vm.heap.alloc(Object::Hashtable(t))?
        }
        "%table-info" => {
            let mut entries = Vec::new();
            for (hash, key, value) in t.entries {
                entries.push(
                    vm.heap
                        .alloc(Object::Vector(vec![hash, key, value], false))?,
                );
            }
            let entries = vm.heap.alloc(Object::Vector(entries, false))?;
            let version = vm.num(Number::Exact(num_rational::BigRational::from_integer(
                t.version.into(),
            )))?;
            vm.heap.alloc(Object::Vector(
                vec![
                    t.hash,
                    t.equivalence,
                    version,
                    Value::Boolean(t.mutable),
                    entries,
                ],
                false,
            ))?
        }
        "%table-check" => {
            check(&t, natural(vm, &args[1])?)?;
            if args[2].truth() && !t.mutable {
                return Err(assertion("Immutable hashtable"));
            }
            Value::Unspecified
        }
        "hashtable-clear!" => {
            if let Some(size) = args.get(1) {
                natural(vm, size)?;
            }
            write(&mut t)?;
            t.entries.clear();
            vm.heap.replace(&args[0], Object::Hashtable(t))?;
            Value::Unspecified
        }
        "%table-set" | "%table-delete" => {
            check(&t, natural(vm, &args[1])?)?;
            write(&mut t)?;
            let index = vm
                .number(&args[2])?
                .as_integer()?
                .to_i64()
                .ok_or_else(|| assertion("Invalid table entry index"))?;
            if index < -1 || index >= t.entries.len() as i64 {
                return Err(assertion("Stale table entry index"));
            }
            if name == "%table-set" {
                let entry = (args[3].clone(), args[4].clone(), args[5].clone());
                if index < 0 {
                    t.entries.push(entry);
                } else {
                    t.entries[index as usize].2 = args[5].clone();
                }
            } else if index >= 0 {
                t.entries.remove(index as usize);
            }
            vm.heap.replace(&args[0], Object::Hashtable(t))?;
            Value::Unspecified
        }
        _ => return Err(Error::new(ErrorKind::State, "Unknown table operation")),
    })
}
