use crate::{
    Error, ErrorKind, Number, Result,
    heap::{Object, Value},
    ports::{Port, port, result_data, store},
    primitives::{Action, check_procedure},
    vm::{Bundle, Vm},
};
use alloc::{vec, vec::Vec};
use num_traits::Signed;
pub(crate) const INTERNAL: &[&str] = &[
    "%make-custom-port",
    "%custom-handler",
    "%custom-token",
    "%custom-chunk",
    "%custom-read-result",
    "%custom-write-result",
    "%custom-position-result",
    "%custom-position-argument",
    "%custom-seek-result",
    "%custom-close-result",
    "%custom-join",
];
fn fail(s: &str) -> Error {
    Error::new(ErrorKind::Assertion, s)
}
pub(crate) fn scheme(vm: &Vm, name: &str, args: Bundle) -> Result<Action> {
    Ok(Action::Apply(vm.standard_procedure(name)?, args))
}
fn num(vm: &mut Vm, n: u64) -> Result<Value> {
    vm.num(Number::Exact(num_rational::BigRational::from_integer(
        n.into(),
    )))
}
fn token(vm: &Vm, p: &Port, v: &Value, open: bool) -> Result<()> {
    if open && p.closed || vm.number(v)?.as_integer()? != p.revision.into() {
        return Err(fail(
            "Custom port changed during callback or continuation reentry",
        ));
    }
    Ok(())
}
fn values(vm: &Vm, v: &Value) -> Result<Bundle> {
    vm.elements(v).map_err(|_| fail("Invalid callback results"))
}
fn single(vm: &Vm, v: &Value) -> Result<Value> {
    let vs = values(vm, v)?;
    if vs.len() != 1 {
        return Err(fail("Custom callback must return one value"));
    }
    Ok(vs[0].clone())
}
pub(crate) fn call(vm: &mut Vm, name: &str, a: Bundle) -> Result<Action> {
    let expected = match name {
        "%make-custom-port" => 9,
        "%custom-handler"
        | "%custom-position-argument"
        | "%custom-join"
        | "%custom-close-result" => 2,
        "%custom-token" => 1,
        "%custom-chunk" | "%custom-position-result" => 3,
        _ => 4,
    };
    if a.len() != expected {
        return Err(Error::new(
            ErrorKind::Arity,
            "Custom port internal argument count mismatch",
        ));
    }
    if name == "%make-custom-port" {
        if !matches!(vm.heap.get(&a[3]), Ok(Object::String(..))) {
            return Err(fail("Expected custom port identifier string"));
        }
        for (i, v) in a[4..].iter().enumerate() {
            let required = i == 0 && a[1].truth() || i == 1 && a[2].truth();
            if required || *v != Value::Boolean(false) {
                check_procedure(vm, v).map_err(|_| fail("Expected custom port callback"))?;
            }
        }
        let mut p = Port::new(Vec::new(), a[0].truth(), a[1].truth(), a[2].truth());
        p.custom = Some(a[4..].to_vec());
        return Ok(Action::Return(vec![vm.heap.alloc(Object::Port(p))?]));
    }
    let mut p = port(vm, &a[0])?;
    let handlers = if name == "%custom-join" {
        Vec::new()
    } else {
        p.custom
            .clone()
            .ok_or_else(|| fail("Expected custom port"))?
    };
    let result = match name {
        "%custom-handler" => {
            if p.closed {
                return Err(fail("Closed custom port"));
            }
            let i = vm.number(&a[1])?.as_index(4)?;
            if handlers[i] == Value::Boolean(false) {
                return Err(fail("Custom port capability is unavailable"));
            }
            handlers[i].clone()
        }
        "%custom-token" => num(vm, p.revision)?,
        "%custom-chunk" => {
            if p.closed {
                return Err(fail("Closed custom port"));
            }
            let count = vm.number(&a[1])?.as_index(vm.limits.heap_bytes / 4)?;
            let n = count.min(p.data.len() - p.position);
            if n == 0 && count != 0 {
                if p.exhausted {
                    p.exhausted = false;
                    store(vm, &a[0], p)?;
                    vm.eof.clone()
                } else {
                    Value::Boolean(false)
                }
            } else {
                let v = result_data(vm, &p.data[p.position..p.position + n], p.textual)?;
                if a[2].truth() {
                    p.position += n;
                    if p.position >= 4096 && p.position >= p.data.len() / 2 {
                        p.data.drain(..p.position);
                        p.position = 0;
                    }
                    store(vm, &a[0], p)?;
                }
                v
            }
        }
        "%custom-read-result" => {
            token(vm, &p, &a[1], true)?;
            let value = single(vm, &a[3])?;
            let data: Vec<u32> = match vm.heap.get(&a[2])? {
                Object::String(s, _) if p.textual => s.iter().map(|c| *c as u32).collect(),
                Object::Bytevector(b, _) if !p.textual => b.iter().map(|b| u32::from(*b)).collect(),
                _ => return Err(fail("Invalid custom callback buffer")),
            };
            let n = vm
                .number(&value)
                .and_then(|n| n.as_index(data.len()))
                .map_err(|_| fail("Invalid custom callback count"))?;
            p.exhausted = n == 0;
            if n > vm.limits.heap_bytes.saturating_sub(p.data.len() * 4) / 4 {
                return Err(Error::new(
                    ErrorKind::Resource,
                    "Custom input buffer limit exceeded",
                ));
            }
            p.data.extend_from_slice(&data[..n]);
            store(vm, &a[0], p)?;
            Value::Unspecified
        }
        "%custom-write-result" => {
            token(vm, &p, &a[1], true)?;
            let requested = vm.number(&a[2])?.as_index(1024)?;
            let value = single(vm, &a[3])?;
            let n = vm
                .number(&value)
                .and_then(|n| n.as_index(requested))
                .map_err(|_| fail("Invalid custom callback count"))?;
            store(vm, &a[0], p)?;
            num(vm, n as u64)?
        }
        "%custom-position-result" => {
            token(vm, &p, &a[1], true)?;
            let cookie = single(vm, &a[2])?;
            let result = if p.textual {
                vm.heap.alloc(Object::PortPosition {
                    owner: a[0].clone(),
                    cookie,
                    ahead: p.data[p.position..].to_vec(),
                })?
            } else {
                let pos = vm
                    .number(&cookie)
                    .and_then(|n| n.as_integer())
                    .map_err(|_| fail("Invalid custom port position"))?
                    - num_bigint::BigInt::from(p.data.len() - p.position);
                if pos.is_negative() {
                    return Err(fail("Negative custom port position"));
                }
                vm.num(Number::Exact(num_rational::BigRational::from_integer(pos)))?
            };
            store(vm, &a[0], p)?;
            result
        }
        "%custom-position-argument" => {
            if p.closed {
                return Err(fail("Closed custom port"));
            }
            if p.textual {
                if let Ok(Object::PortPosition { owner, cookie, .. }) = vm.heap.get(&a[1]) {
                    if *owner != a[0] {
                        return Err(fail("Position belongs to another custom port"));
                    }
                    cookie.clone()
                } else {
                    a[1].clone()
                }
            } else {
                if vm
                    .number(&a[1])
                    .and_then(|n| n.as_integer())
                    .map_err(|_| fail("Invalid custom port position"))?
                    .is_negative()
                {
                    return Err(fail("Negative custom port position"));
                }
                a[1].clone()
            }
        }
        "%custom-seek-result" => {
            token(vm, &p, &a[1], true)?;
            let ahead = if let Ok(Object::PortPosition { owner, ahead, .. }) = vm.heap.get(&a[2]) {
                if *owner != a[0] {
                    return Err(fail("Position belongs to another custom port"));
                }
                ahead.clone()
            } else {
                Vec::new()
            };
            p.position = 0;
            p.data = ahead;
            p.exhausted = false;
            store(vm, &a[0], p)?;
            Value::Unspecified
        }
        "%custom-close-result" => {
            token(vm, &p, &a[1], false)?;
            store(vm, &a[0], p)?;
            Value::Unspecified
        }
        "%custom-join" => {
            let mut chunks = vm.elements(&a[1])?;
            chunks.reverse();
            let mut data = Vec::new();
            for chunk in chunks {
                let next: Vec<u32> = match vm.heap.get(&chunk)? {
                    Object::String(s, _) if p.textual => s.iter().map(|c| *c as u32).collect(),
                    Object::Bytevector(b, _) if !p.textual => {
                        b.iter().map(|b| u32::from(*b)).collect()
                    }
                    _ => return Err(fail("Invalid custom read chunk")),
                };
                if next.len() > vm.limits.heap_bytes.saturating_sub(data.len() * 4) / 4 {
                    return Err(Error::new(
                        ErrorKind::Resource,
                        "Custom read exceeds heap limit",
                    ));
                }
                data.extend(next);
            }
            result_data(vm, &data, p.textual)?
        }
        _ => {
            return Err(Error::new(
                ErrorKind::State,
                "Unknown custom port operation",
            ));
        }
    };
    Ok(Action::Return(vec![result]))
}
