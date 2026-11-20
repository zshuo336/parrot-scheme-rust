use crate::{
    Error, ErrorKind, Number, Result,
    heap::{Object, Value},
    vm::{Bundle, Vm},
};
use alloc::{collections::BTreeSet, string::ToString, vec, vec::Vec};
use core::cmp::Ordering;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive, Zero};

pub(crate) const NAMES: &[&str] = &[
    "+",
    "-",
    "*",
    "/",
    "=",
    "<",
    ">",
    "<=",
    ">=",
    "zero?",
    "positive?",
    "negative?",
    "odd?",
    "even?",
    "abs",
    "max",
    "min",
    "number?",
    "complex?",
    "real?",
    "rational?",
    "integer?",
    "exact?",
    "inexact?",
    "exact",
    "inexact",
    "exact->inexact",
    "inexact->exact",
    "numerator",
    "denominator",
    "quotient",
    "remainder",
    "modulo",
    "number->string",
    "string->number",
    "not",
    "boolean?",
    "boolean=?",
    "eq?",
    "eqv?",
    "equal?",
    "symbol?",
    "symbol=?",
    "symbol->string",
    "string->symbol",
    "procedure?",
    "cons",
    "car",
    "cdr",
    "caar",
    "cadr",
    "cdar",
    "cddr",
    "caaar",
    "caadr",
    "cadar",
    "caddr",
    "cdaar",
    "cdadr",
    "cddar",
    "cdddr",
    "caaaar",
    "caaadr",
    "caadar",
    "caaddr",
    "cadaar",
    "cadadr",
    "caddar",
    "cadddr",
    "cdaaar",
    "cdaadr",
    "cdadar",
    "cdaddr",
    "cddaar",
    "cddadr",
    "cdddar",
    "cddddr",
    "set-car!",
    "set-cdr!",
    "pair?",
    "null?",
    "list?",
    "list",
    "length",
    "append",
    "reverse",
    "list-ref",
    "list-tail",
    "vector?",
    "vector",
    "make-vector",
    "vector-length",
    "vector-ref",
    "vector-set!",
    "vector-fill!",
    "vector->list",
    "list->vector",
    "string?",
    "string",
    "make-string",
    "string-length",
    "string-ref",
    "string-set!",
    "string-fill!",
    "substring",
    "string-append",
    "string-copy",
    "string->list",
    "list->string",
    "string=?",
    "string<?",
    "string>?",
    "string<=?",
    "string>=?",
    "char?",
    "char->integer",
    "integer->char",
    "char=?",
    "char<?",
    "char>?",
    "char<=?",
    "char>=?",
    "bytevector?",
    "make-bytevector",
    "bytevector-length",
    "bytevector-u8-ref",
    "bytevector-u8-set!",
    "bytevector-copy",
    "bytevector-fill!",
    "u8-list->bytevector",
    "bytevector->u8-list",
    "apply",
    "values",
    "call-with-values",
    "call/cc",
    "call-with-current-continuation",
    "display",
    "write",
    "newline",
    "write-char",
    "exit",
    "assertion-violation",
    "error",
    "dynamic-wind",
    "with-exception-handler",
    "raise",
    "raise-continuable",
];
pub(crate) enum Action {
    Return(Bundle),
    Apply(Value, Bundle),
    Initialize(Value, Value),
    Values(Value, Value),
    Capture(Value),
    Wind(Value, Value, Value),
    WithHandler(Value, Value),
    Raise(Value, bool),
    RaiseCoded(Value, ErrorKind),
    Exit(i32),
}
fn err(kind: ErrorKind, msg: &str) -> Error {
    Error::new(kind, msg)
}
fn arity(a: &[Value], min: usize, max: usize) -> Result<()> {
    if a.len() < min || a.len() > max {
        Err(err(ErrorKind::Arity, "Primitive argument count mismatch"))
    } else {
        Ok(())
    }
}
fn exact_int(vm: &Vm, v: &Value) -> Result<BigInt> {
    vm.number(v)?.as_integer()
}
fn index(vm: &Vm, v: &Value, max: usize) -> Result<usize> {
    vm.number(v)?.as_index(max)
}
fn string(vm: &Vm, v: &Value) -> Result<Vec<char>> {
    match vm.heap.get(v)? {
        Object::String(s, _) => Ok(s.clone()),
        _ => Err(err(ErrorKind::Type, "Expected string")),
    }
}
fn character(v: &Value) -> Result<char> {
    if let Value::Character(c) = v {
        Ok(*c)
    } else {
        Err(err(ErrorKind::Type, "Expected character"))
    }
}
fn pair(vm: &Vm, v: &Value) -> Result<(Value, Value, bool)> {
    match vm.heap.get(v)? {
        Object::Pair(a, b, m) => Ok((a.clone(), b.clone(), *m)),
        _ => Err(err(ErrorKind::Type, "Expected pair")),
    }
}
fn vector(vm: &Vm, v: &Value) -> Result<(Vec<Value>, bool)> {
    match vm.heap.get(v)? {
        Object::Vector(xs, m) => Ok((xs.clone(), *m)),
        _ => Err(err(ErrorKind::Type, "Expected vector")),
    }
}
fn bytevector(vm: &Vm, v: &Value) -> Result<(Vec<u8>, bool)> {
    match vm.heap.get(v)? {
        Object::Bytevector(xs, m) => Ok((xs.clone(), *m)),
        _ => Err(err(ErrorKind::Type, "Expected bytevector")),
    }
}
fn mutable(m: bool) -> Result<()> {
    if m {
        Ok(())
    } else {
        Err(err(ErrorKind::Assertion, "Mutation of immutable literal"))
    }
}
pub(crate) fn eqv(vm: &Vm, a: &Value, b: &Value) -> bool {
    match (vm.heap.get(a), vm.heap.get(b)) {
        (Ok(Object::Number(x)), Ok(Object::Number(y))) => x.equivalent(y),
        (Ok(Object::HostReference(x)), Ok(Object::HostReference(y))) => x == y,
        _ => a == b,
    }
}
fn equal(vm: &Vm, a: &Value, b: &Value) -> Result<bool> {
    let mut todo = vec![(a.clone(), b.clone())];
    let mut seen = BTreeSet::new();
    let mut fuel = 0;
    while let Some((a, b)) = todo.pop() {
        fuel += 1;
        if fuel > vm.limits.stack_values {
            return Err(err(
                ErrorKind::Resource,
                "Equality traversal limit exceeded",
            ));
        }
        if eqv(vm, &a, &b) {
            continue;
        }
        let (Value::Object(ai), Value::Object(bi)) = (&a, &b) else {
            return Ok(false);
        };
        if !seen.insert((*ai, *bi)) {
            continue;
        }
        match (vm.heap.get(&a)?, vm.heap.get(&b)?) {
            (Object::String(a, _), Object::String(b, _)) if a == b => {}
            (Object::Bytevector(a, _), Object::Bytevector(b, _)) if a == b => {}
            (Object::Pair(a, b, _), Object::Pair(c, d, _)) => {
                todo.push((a.clone(), c.clone()));
                todo.push((b.clone(), d.clone()));
            }
            (Object::Vector(a, _), Object::Vector(b, _)) if a.len() == b.len() => {
                todo.extend(a.iter().cloned().zip(b.iter().cloned()))
            }
            _ => return Ok(false),
        }
    }
    Ok(true)
}
fn relation(name: &str, order: Option<Ordering>) -> bool {
    match name {
        "=" | "string=?" | "char=?" => order == Some(Ordering::Equal),
        "<" | "string<?" | "char<?" => order == Some(Ordering::Less),
        ">" | "string>?" | "char>?" => order == Some(Ordering::Greater),
        "<=" | "string<=?" | "char<=?" => matches!(order, Some(Ordering::Less | Ordering::Equal)),
        _ => matches!(order, Some(Ordering::Greater | Ordering::Equal)),
    }
}

pub(crate) fn call(vm: &mut Vm, name: &str, a: Bundle) -> Result<Action> {
    let value = match name {
        "+" | "-" | "*" | "/" => {
            arity(
                &a,
                if name == "-" || name == "/" { 1 } else { 0 },
                usize::MAX,
            )?;
            let op = name.chars().next().unwrap();
            let mut ns = a.iter().map(|v| vm.number(v)).collect::<Result<Vec<_>>>()?;
            if name == "-" && ns.len() == 1 {
                let n = ns.remove(0);
                return Ok(Action::Return(vec![vm.num(n.negated())?]));
            }
            let mut result = if name == "+" && ns.is_empty() {
                Number::integer(0)
            } else if name == "*" {
                Number::one()
            } else if ns.len() == 1 {
                if name == "/" {
                    Number::one()
                } else {
                    ns.remove(0)
                }
            } else {
                ns.remove(0)
            };
            for n in ns {
                result = result.calculate(&n, op, vm.limits.number_bits)?;
            }
            vm.num(result)?
        }
        "=" | "<" | ">" | "<=" | ">=" => {
            arity(&a, 2, usize::MAX)?;
            let ns = a.iter().map(|v| vm.number(v)).collect::<Result<Vec<_>>>()?;
            if name != "=" {
                for n in &ns {
                    n.real()?;
                }
            }
            Value::Boolean(ns.windows(2).all(|w| {
                if name == "=" {
                    w[0].numeric_equal(&w[1])
                } else {
                    relation(name, w[0].compare(&w[1]))
                }
            }))
        }
        "number?" | "complex?" | "real?" | "rational?" | "integer?" | "exact?" | "inexact?" => {
            arity(&a, 1, 1)?;
            let n = vm.number(&a[0]);
            let yes = match name {
                "number?" | "complex?" => n.is_ok(),
                "real?" => n.as_ref().is_ok_and(|n| n.real().is_ok()),
                "rational?" => n
                    .as_ref()
                    .is_ok_and(|n| n.real().is_ok() && (n.is_exact() || n.as_f64().is_finite())),
                "integer?" => n.as_ref().is_ok_and(|n| match n {
                    Number::Exact(v) => v.is_integer(),
                    Number::Inexact(v) => v.is_finite() && *v % 1.0 == 0.0,
                    Number::Complex(_) => false,
                }),
                "exact?" => n?.is_exact(),
                _ => !n?.is_exact(),
            };
            Value::Boolean(yes)
        }
        "zero?" | "positive?" | "negative?" | "odd?" | "even?" => {
            arity(&a, 1, 1)?;
            let n = vm.number(&a[0])?;
            if name != "zero?" {
                n.real()?;
            }
            Value::Boolean(match name {
                "zero?" => n.is_zero(),
                "positive?" => n.compare(&Number::integer(0)) == Some(Ordering::Greater),
                "negative?" => n.compare(&Number::integer(0)) == Some(Ordering::Less),
                _ => {
                    let n = match n {
                        Number::Inexact(v) if v.is_finite() && v % 1.0 == 0.0 => {
                            BigRational::from_float(v).unwrap().to_integer()
                        }
                        n => n.as_integer()?,
                    };
                    let even = (n % BigInt::from(2)).is_zero();
                    if name == "even?" { even } else { !even }
                }
            })
        }
        "abs" => {
            arity(&a, 1, 1)?;
            let n = vm.number(&a[0])?;
            n.real()?;
            vm.num(match n {
                Number::Exact(n) => Number::Exact(n.abs()),
                Number::Inexact(n) => Number::Inexact(n.abs()),
                Number::Complex(_) => unreachable!(),
            })?
        }
        "min" | "max" => {
            arity(&a, 1, usize::MAX)?;
            let ns = a.iter().map(|v| vm.number(v)).collect::<Result<Vec<_>>>()?;
            for n in &ns {
                n.real()?;
            }
            let inexact = ns.iter().any(|n| matches!(n, Number::Inexact(_)));
            let mut best = ns[0].clone();
            for n in &ns[1..] {
                let order = n.compare(&best);
                if order.is_none() {
                    best = Number::Inexact(f64::NAN);
                    break;
                }
                if order
                    == Some(if name == "min" {
                        Ordering::Less
                    } else {
                        Ordering::Greater
                    })
                {
                    best = n.clone();
                }
            }
            if inexact {
                best = Number::Inexact(best.as_f64());
            }
            vm.num(best)?
        }
        "exact" | "inexact->exact" | "inexact" | "exact->inexact" => {
            arity(&a, 1, 1)?;
            let n = vm.number(&a[0])?;
            let n = n.converted(name == "exact" || name == "inexact->exact")?;
            vm.num(n)?
        }
        "numerator" | "denominator" => {
            arity(&a, 1, 1)?;
            let n = vm.number(&a[0])?;
            n.real()?;
            let inexact = matches!(n, Number::Inexact(_));
            let r = match n {
                Number::Exact(r) => r,
                Number::Inexact(v) => BigRational::from_float(v)
                    .ok_or_else(|| err(ErrorKind::Assertion, "Expected finite rational"))?,
                Number::Complex(_) => unreachable!(),
            };
            let n = if name == "numerator" {
                r.numer()
            } else {
                r.denom()
            };
            vm.num(if inexact {
                Number::Inexact(n.to_f64().unwrap_or(f64::INFINITY))
            } else {
                Number::Exact(BigRational::from_integer(n.clone()))
            })?
        }
        "quotient" | "remainder" | "modulo" => {
            arity(&a, 2, 2)?;
            let ns = a.iter().map(|v| vm.number(v)).collect::<Result<Vec<_>>>()?;
            let inexact = ns.iter().any(|n| matches!(n, Number::Inexact(_)));
            let integer = |n: &Number| match n {
                Number::Inexact(v) if v.is_finite() && v % 1.0 == 0.0 => {
                    Ok(BigRational::from_float(*v).unwrap().to_integer())
                }
                n => n.as_integer(),
            };
            let x = integer(&ns[0])?;
            let y = integer(&ns[1])?;
            if y.is_zero() {
                return Err(err(ErrorKind::Assertion, "Integer division by zero"));
            }
            let result = if name == "quotient" {
                x / y
            } else {
                let r = x % &y;
                if name == "modulo" && !r.is_zero() && r.is_negative() != y.is_negative() {
                    r + y
                } else {
                    r
                }
            };
            let n = Number::Exact(BigRational::from_integer(result));
            vm.num(if inexact {
                Number::Inexact(n.as_f64())
            } else {
                n
            })?
        }
        "number->string" => {
            arity(&a, 1, 3)?;
            let n = vm.number(&a[0])?;
            let radix = numeric_radix(vm, &a)?;
            if a.len() == 3 {
                exact_int(vm, &a[2])?
                    .to_u32()
                    .filter(|n| *n > 0)
                    .ok_or_else(|| err(ErrorKind::Assertion, "Invalid precision"))?;
            }
            vm.heap.alloc(Object::String(
                n.write_radix(radix)?.chars().collect(),
                true,
            ))?
        }
        "string->number" => {
            arity(&a, 1, 2)?;
            let radix = numeric_radix(vm, &a)?;
            let mut s: alloc::string::String = string(vm, &a[0])?.iter().collect();
            if a.len() > 1 && !s.starts_with('#') {
                s = alloc::format!(
                    "{}{}",
                    match radix {
                        2 => "#b",
                        8 => "#o",
                        16 => "#x",
                        _ => "#d",
                    },
                    s
                );
            }
            match Number::parse(&s, vm.limits.number_bits) {
                Ok(Some(n)) => vm.num(n)?,
                Ok(None) => Value::Boolean(false),
                Err(e) if e.kind == ErrorKind::Reader => Value::Boolean(false),
                Err(e) => return Err(e),
            }
        }
        "not" => {
            arity(&a, 1, 1)?;
            Value::Boolean(!a[0].truth())
        }
        "boolean?" | "symbol?" | "char?" | "string?" | "pair?" | "vector?" | "bytevector?"
        | "procedure?" | "null?" | "list?" => {
            arity(&a, 1, 1)?;
            let v = &a[0];
            Value::Boolean(match name {
                "boolean?" => matches!(v, Value::Boolean(_)),
                "symbol?" => matches!(v, Value::Symbol(_)),
                "char?" => matches!(v, Value::Character(_)),
                "null?" => *v == Value::Nil,
                "list?" => vm.elements(v).is_ok(),
                "string?" => matches!(vm.heap.get(v), Ok(Object::String(..))),
                "pair?" => matches!(vm.heap.get(v), Ok(Object::Pair(..))),
                "vector?" => matches!(vm.heap.get(v), Ok(Object::Vector(..))),
                "bytevector?" => matches!(vm.heap.get(v), Ok(Object::Bytevector(..))),
                _ => {
                    matches!(
                        v,
                        Value::Primitive(_) | Value::Host(_) | Value::NativeHost(_)
                    ) || matches!(
                        vm.heap.get(v),
                        Ok(Object::Closure { .. }
                            | Object::CaseClosure(_)
                            | Object::Continuation(_))
                            | Ok(Object::Native(_))
                    )
                }
            })
        }
        "eq?" | "eqv?" | "equal?" => {
            arity(&a, 2, 2)?;
            Value::Boolean(if name == "equal?" {
                equal(vm, &a[0], &a[1])?
            } else {
                eqv(vm, &a[0], &a[1])
            })
        }
        "boolean=?" | "symbol=?" => {
            arity(&a, 2, usize::MAX)?;
            for v in &a {
                if !(if name == "boolean=?" {
                    matches!(v, Value::Boolean(_))
                } else {
                    matches!(v, Value::Symbol(_))
                }) {
                    return Err(err(
                        ErrorKind::Type,
                        "Expected uniform boolean/symbol arguments",
                    ));
                }
            }
            Value::Boolean(a.windows(2).all(|w| w[0] == w[1]))
        }
        "symbol->string" => {
            arity(&a, 1, 1)?;
            let Value::Symbol(s) = &a[0] else {
                return Err(err(ErrorKind::Type, "Expected symbol"));
            };
            vm.heap.alloc(Object::String(s.chars().collect(), false))?
        }
        "string->symbol" => {
            arity(&a, 1, 1)?;
            Value::Symbol(string(vm, &a[0])?.iter().collect())
        }
        "cons" => {
            arity(&a, 2, 2)?;
            vm.heap
                .alloc(Object::Pair(a[0].clone(), a[1].clone(), true))?
        }
        "car" | "cdr" => {
            arity(&a, 1, 1)?;
            let (x, y, _) = pair(vm, &a[0])?;
            if name == "car" { x } else { y }
        }
        _ if (4..=6).contains(&name.len())
            && name.starts_with('c')
            && name.ends_with('r')
            && name[1..name.len() - 1]
                .bytes()
                .all(|c| c == b'a' || c == b'd') =>
        {
            arity(&a, 1, 1)?;
            let mut v = a[0].clone();
            for c in name[1..name.len() - 1].chars().rev() {
                let (x, y, _) = pair(vm, &v)?;
                v = if c == 'a' { x } else { y };
            }
            v
        }
        "set-car!" | "set-cdr!" => {
            arity(&a, 2, 2)?;
            let (mut x, mut y, m) = pair(vm, &a[0])?;
            mutable(m)?;
            if name == "set-car!" {
                x = a[1].clone();
            } else {
                y = a[1].clone();
            }
            vm.heap.replace(&a[0], Object::Pair(x, y, m))?;
            Value::Unspecified
        }
        "list" => vm.list(&a, Value::Nil, true)?,
        "length" => {
            arity(&a, 1, 1)?;
            let size = vm.elements(&a[0])?.len();
            vm.num(Number::integer(size as i64))?
        }
        "append" => {
            if a.is_empty() {
                Value::Nil
            } else {
                let mut xs = Vec::new();
                for list in &a[..a.len() - 1] {
                    xs.extend(vm.elements(list)?);
                }
                vm.list(&xs, a.last().unwrap().clone(), true)?
            }
        }
        "reverse" => {
            arity(&a, 1, 1)?;
            let mut xs = vm.elements(&a[0])?;
            xs.reverse();
            vm.list(&xs, Value::Nil, true)?
        }
        "list-tail" | "list-ref" => {
            arity(&a, 2, 2)?;
            let n = index(vm, &a[1], vm.limits.stack_values)?;
            let mut v = a[0].clone();
            for _ in 0..n {
                v = pair(vm, &v)?.1;
            }
            if name == "list-ref" {
                pair(vm, &v)?.0
            } else {
                v
            }
        }
        "vector" => vm.heap.alloc(Object::Vector(a, true))?,
        "make-vector" => {
            arity(&a, 1, 2)?;
            let n = index(
                vm,
                &a[0],
                vm.limits.heap_bytes / core::mem::size_of::<Value>(),
            )?;
            vm.heap.alloc(Object::Vector(
                vec![a.get(1).cloned().unwrap_or(Value::Unspecified); n],
                true,
            ))?
        }
        "vector-length" => {
            arity(&a, 1, 1)?;
            let n = vector(vm, &a[0])?.0.len();
            vm.num(Number::integer(n as i64))?
        }
        "vector-ref" => {
            arity(&a, 2, 2)?;
            let (xs, _) = vector(vm, &a[0])?;
            let n = index(vm, &a[1], xs.len())?;
            xs.get(n)
                .cloned()
                .ok_or_else(|| err(ErrorKind::Range, "Vector index out of range"))?
        }
        "vector-set!" | "vector-fill!" => {
            arity(
                &a,
                if name == "vector-set!" { 3 } else { 2 },
                if name == "vector-set!" { 3 } else { 2 },
            )?;
            let (mut xs, m) = vector(vm, &a[0])?;
            mutable(m)?;
            if name == "vector-set!" {
                let n = index(vm, &a[1], xs.len())?;
                *xs.get_mut(n)
                    .ok_or_else(|| err(ErrorKind::Range, "Vector index out of range"))? =
                    a[2].clone();
            } else {
                xs.fill(a[1].clone());
            }
            vm.heap.replace(&a[0], Object::Vector(xs, m))?;
            Value::Unspecified
        }
        "vector->list" => {
            arity(&a, 1, 1)?;
            let (xs, _) = vector(vm, &a[0])?;
            vm.list(&xs, Value::Nil, true)?
        }
        "list->vector" => {
            arity(&a, 1, 1)?;
            let xs = vm.elements(&a[0])?;
            vm.heap.alloc(Object::Vector(xs, true))?
        }
        "string" => {
            let s = a.iter().map(character).collect::<Result<Vec<_>>>()?;
            vm.heap.alloc(Object::String(s, true))?
        }
        "make-string" => {
            arity(&a, 1, 2)?;
            let n = index(vm, &a[0], vm.limits.heap_bytes / 4)?;
            let c = a.get(1).map(character).transpose()?.unwrap_or('\0');
            vm.heap.alloc(Object::String(vec![c; n], true))?
        }
        "string-length" => {
            arity(&a, 1, 1)?;
            let n = string(vm, &a[0])?.len();
            vm.num(Number::integer(n as i64))?
        }
        "string-ref" => {
            arity(&a, 2, 2)?;
            let s = string(vm, &a[0])?;
            let n = index(vm, &a[1], s.len())?;
            Value::Character(
                *s.get(n)
                    .ok_or_else(|| err(ErrorKind::Range, "String index out of range"))?,
            )
        }
        "string-set!" | "string-fill!" => {
            arity(
                &a,
                if name == "string-set!" { 3 } else { 2 },
                if name == "string-set!" { 3 } else { 2 },
            )?;
            let Object::String(mut s, m) = vm.heap.get(&a[0])?.clone() else {
                return Err(err(ErrorKind::Type, "Expected string"));
            };
            mutable(m)?;
            if name == "string-set!" {
                let n = index(vm, &a[1], s.len())?;
                *s.get_mut(n)
                    .ok_or_else(|| err(ErrorKind::Range, "String index out of range"))? =
                    character(&a[2])?;
            } else {
                s.fill(character(&a[1])?);
            }
            vm.heap.replace(&a[0], Object::String(s, m))?;
            Value::Unspecified
        }
        "substring" => {
            arity(&a, 3, 3)?;
            let s = string(vm, &a[0])?;
            let start = index(vm, &a[1], s.len())?;
            let end = index(vm, &a[2], s.len())?;
            let s = s
                .get(start..end)
                .ok_or_else(|| err(ErrorKind::Range, "Reversed substring range"))?
                .to_vec();
            vm.heap.alloc(Object::String(s, true))?
        }
        "string-append" => {
            let mut s = Vec::new();
            for v in &a {
                let t = string(vm, v)?;
                if s.len() + t.len() > vm.limits.heap_bytes / 4 {
                    return Err(err(ErrorKind::Resource, "String size limit exceeded"));
                }
                s.extend(t);
            }
            vm.heap.alloc(Object::String(s, true))?
        }
        "string-copy" => {
            arity(&a, 1, 1)?;
            let s = string(vm, &a[0])?;
            vm.heap.alloc(Object::String(s, true))?
        }
        "string->list" => {
            arity(&a, 1, 1)?;
            let xs = string(vm, &a[0])?
                .into_iter()
                .map(Value::Character)
                .collect::<Vec<_>>();
            vm.list(&xs, Value::Nil, true)?
        }
        "list->string" => {
            arity(&a, 1, 1)?;
            let xs = vm.elements(&a[0])?;
            let s = xs.iter().map(character).collect::<Result<Vec<_>>>()?;
            vm.heap.alloc(Object::String(s, true))?
        }
        "string=?" | "string<?" | "string>?" | "string<=?" | "string>=?" => {
            arity(&a, 2, usize::MAX)?;
            let ss = a
                .iter()
                .map(|v| string(vm, v))
                .collect::<Result<Vec<_>>>()?;
            Value::Boolean(ss.windows(2).all(|w| relation(name, Some(w[0].cmp(&w[1])))))
        }
        "char=?" | "char<?" | "char>?" | "char<=?" | "char>=?" => {
            arity(&a, 2, usize::MAX)?;
            let cs = a.iter().map(character).collect::<Result<Vec<_>>>()?;
            Value::Boolean(cs.windows(2).all(|w| relation(name, Some(w[0].cmp(&w[1])))))
        }
        "char->integer" => {
            arity(&a, 1, 1)?;
            vm.num(Number::integer(character(&a[0])? as i64))?
        }
        "integer->char" => {
            arity(&a, 1, 1)?;
            let n = index(vm, &a[0], 0x10ffff)?;
            Value::Character(
                char::from_u32(n as u32)
                    .ok_or_else(|| err(ErrorKind::Range, "Invalid Unicode scalar"))?,
            )
        }
        "make-bytevector" => {
            arity(&a, 1, 2)?;
            let n = index(vm, &a[0], vm.limits.heap_bytes)?;
            let fill = if let Some(v) = a.get(1) {
                let n = exact_int(vm, v)?
                    .to_i16()
                    .filter(|n| (-128..=255).contains(n))
                    .ok_or_else(|| err(ErrorKind::Range, "Invalid byte fill"))?;
                n as u8
            } else {
                0
            };
            vm.heap.alloc(Object::Bytevector(vec![fill; n], true))?
        }
        "bytevector-length" => {
            arity(&a, 1, 1)?;
            let n = bytevector(vm, &a[0])?.0.len();
            vm.num(Number::integer(n as i64))?
        }
        "bytevector-u8-ref" => {
            arity(&a, 2, 2)?;
            let (xs, _) = bytevector(vm, &a[0])?;
            let n = index(vm, &a[1], xs.len())?;
            let byte = *xs
                .get(n)
                .ok_or_else(|| err(ErrorKind::Range, "Bytevector index out of range"))?;
            vm.num(Number::integer(byte.into()))?
        }
        "bytevector-u8-set!" | "bytevector-fill!" => {
            arity(
                &a,
                if name == "bytevector-u8-set!" { 3 } else { 2 },
                if name == "bytevector-u8-set!" { 3 } else { 2 },
            )?;
            let (mut xs, m) = bytevector(vm, &a[0])?;
            mutable(m)?;
            if name == "bytevector-u8-set!" {
                let n = index(vm, &a[1], xs.len())?;
                let b = index(vm, &a[2], 255)? as u8;
                *xs.get_mut(n)
                    .ok_or_else(|| err(ErrorKind::Range, "Bytevector index out of range"))? = b;
            } else {
                let b = exact_int(vm, &a[1])?
                    .to_i16()
                    .filter(|n| (-128..=255).contains(n))
                    .ok_or_else(|| err(ErrorKind::Range, "Invalid byte fill"))?;
                xs.fill(b as u8);
            }
            vm.heap.replace(&a[0], Object::Bytevector(xs, m))?;
            Value::Unspecified
        }
        "bytevector-copy" => {
            arity(&a, 1, 1)?;
            let (xs, _) = bytevector(vm, &a[0])?;
            vm.heap.alloc(Object::Bytevector(xs, true))?
        }
        "u8-list->bytevector" => {
            arity(&a, 1, 1)?;
            let xs = vm.elements(&a[0])?;
            let bytes = xs
                .iter()
                .map(|v| index(vm, v, 255).map(|n| n as u8))
                .collect::<Result<Vec<_>>>()?;
            vm.heap.alloc(Object::Bytevector(bytes, true))?
        }
        "bytevector->u8-list" => {
            arity(&a, 1, 1)?;
            let (xs, _) = bytevector(vm, &a[0])?;
            let values = xs
                .into_iter()
                .map(|b| vm.num(Number::integer(b.into())))
                .collect::<Result<Vec<_>>>()?;
            vm.list(&values, Value::Nil, true)?
        }
        "values" => return Ok(Action::Return(a)),
        "apply" => {
            arity(&a, 2, usize::MAX)?;
            let mut args = a[1..a.len() - 1].to_vec();
            args.extend(vm.elements(a.last().unwrap())?);
            return Ok(Action::Apply(a[0].clone(), args));
        }
        "call-with-values" => {
            arity(&a, 2, 2)?;
            return Ok(Action::Values(a[0].clone(), a[1].clone()));
        }
        "call/cc" | "call-with-current-continuation" => {
            arity(&a, 1, 1)?;
            return Ok(Action::Capture(a[0].clone()));
        }
        "dynamic-wind" => {
            arity(&a, 3, 3)?;
            return Ok(Action::Wind(a[0].clone(), a[1].clone(), a[2].clone()));
        }
        "with-exception-handler" => {
            arity(&a, 2, 2)?;
            for proc in &a {
                check_procedure(vm, proc)?;
            }
            return Ok(Action::WithHandler(a[0].clone(), a[1].clone()));
        }
        "raise" | "raise-continuable" => {
            arity(&a, 1, 1)?;
            return Ok(Action::Raise(a[0].clone(), name == "raise-continuable"));
        }
        "display" | "write" => {
            arity(&a, 1, 2)?;
            let text = vm.render(&a[0], name == "display")?;
            return crate::ports::write_text(vm, a.get(1).cloned(), &text);
        }
        "newline" => {
            arity(&a, 0, 1)?;
            return crate::ports::write_text(vm, a.first().cloned(), "\n");
        }
        "write-char" => {
            arity(&a, 1, 2)?;
            return crate::ports::write_text(vm, a.get(1).cloned(), &character(&a[0])?.to_string());
        }
        "exit" => {
            arity(&a, 0, 1)?;
            let code = match a.first() {
                None | Some(Value::Boolean(true)) => 0,
                Some(Value::Boolean(false)) => 1,
                Some(v) => exact_int(vm, v)?
                    .to_i32()
                    .ok_or_else(|| err(ErrorKind::Range, "Exit code out of range"))?,
            };
            return Ok(Action::Exit(code));
        }
        "%standard-failure" => {
            arity(&a, 2, 2)?;
            return Err(err(
                ErrorKind::Assertion,
                &string(vm, &a[1])?.iter().collect::<alloc::string::String>(),
            ));
        }
        "assertion-violation" | "error" => {
            arity(&a, 2, usize::MAX)?;
            if !matches!(&a[0], Value::Boolean(false) | Value::Symbol(_))
                && !matches!(vm.heap.get(&a[0]), Ok(Object::String(..)))
            {
                return Err(err(ErrorKind::Type, "Invalid who"));
            }
            let message = string(vm, &a[1])?.iter().collect::<alloc::string::String>();
            let who = if a[0] == Value::Boolean(false) {
                None
            } else {
                Some(a[0].clone())
            };
            let condition = vm.failure_condition(
                if name == "error" {
                    "&error"
                } else {
                    "&assertion"
                },
                &message,
                who,
                a[2..].to_vec(),
            )?;
            return Ok(Action::Raise(condition, false));
        }
        _ if crate::syntax::NAMES.contains(&name) || crate::syntax::INTERNAL.contains(&name) => {
            return crate::syntax::call(vm, name, a);
        }
        _ if crate::codecs::NAMES.contains(&name) => return crate::codecs::call(vm, name, a),
        _ if crate::custom_ports::INTERNAL.contains(&name) => {
            return crate::custom_ports::call(vm, name, a);
        }
        _ if crate::ports::NAMES.contains(&name) || crate::ports::INTERNAL.contains(&name) => {
            return crate::ports::call(vm, name, a);
        }
        _ if crate::hashtables::NAMES.contains(&name)
            || crate::hashtables::INTERNAL.contains(&name) =>
        {
            crate::hashtables::call(vm, name, a)?
        }
        _ if crate::unicode::NAMES.contains(&name) => crate::unicode::call(vm, name, a)?,
        _ if crate::files::NAMES.contains(&name) || crate::files::INTERNAL.contains(&name) => {
            return crate::files::call(vm, name, a);
        }
        _ if crate::programs::NAMES.contains(&name) => return crate::programs::call(vm, a),
        _ if crate::evaluation::NAMES.contains(&name) => {
            return crate::evaluation::call(vm, name, a);
        }
        _ if crate::complex::NAMES.contains(&name) => return crate::complex::call(vm, name, a),
        _ if crate::flonums::NAMES.contains(&name) => return crate::flonums::call(vm, name, a),
        _ if crate::promises::INTERNAL.contains(&name) => crate::promises::call(vm, name, a)?,
        _ if crate::numeric::NAMES.contains(&name) => return crate::numeric::call(vm, name, a),
        _ if crate::integers::NAMES.contains(&name) => return crate::integers::call(vm, name, a),
        _ if crate::enumerations::NAMES.contains(&name)
            || crate::enumerations::INTERNAL.contains(&name) =>
        {
            crate::enumerations::call(vm, name, a)?
        }
        _ if crate::bytevectors::NAMES.contains(&name) => crate::bytevectors::call(vm, name, a)?,
        _ if crate::conditions::names().any(|n| n == name) => {
            crate::conditions::call(vm, name, &a)?
        }
        _ if crate::records::NAMES.contains(&name) || crate::records::INTERNAL.contains(&name) => {
            return crate::records::call(vm, name, a);
        }
        _ if crate::stdlib::EXPORTS.contains(&name) || name == "%file-options" => {
            return Ok(Action::Apply(vm.standard_procedure(name)?, a));
        }
        _ => return Err(err(ErrorKind::Unsupported, "Primitive not implemented")),
    };
    Ok(Action::Return(vec![value]))
}

fn numeric_radix(vm: &Vm, a: &[Value]) -> Result<u32> {
    if a.len() < 2 {
        return Ok(10);
    }
    exact_int(vm, &a[1])?
        .to_u32()
        .filter(|n| matches!(n, 2 | 8 | 10 | 16))
        .ok_or_else(|| err(ErrorKind::Assertion, "Expected radix 2, 8, 10 or 16"))
}
pub(crate) fn check_procedure(vm: &Vm, value: &Value) -> Result<()> {
    if matches!(
        value,
        Value::Primitive(_) | Value::Host(_) | Value::NativeHost(_)
    ) || matches!(
        vm.heap.get(value),
        Ok(Object::Closure { .. }
            | Object::CaseClosure(_)
            | Object::Continuation(_)
            | Object::Native(_))
    ) {
        Ok(())
    } else {
        Err(err(ErrorKind::Type, "Expected procedure"))
    }
}
