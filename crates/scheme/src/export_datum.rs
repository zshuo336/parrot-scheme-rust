use super::{Datum, Error, ErrorKind, Object, Result, Value, Vm, object_id};
use alloc::{boxed::Box, string::String, vec::Vec};

enum Frame {
    Vector {
        id: usize,
        at: usize,
        values: Vec<Datum>,
        depth: usize,
    },
    List {
        ids: Vec<usize>,
        values: Vec<Datum>,
        tail: Value,
        dotted: bool,
        depth: usize,
    },
}

fn allocation() -> Error {
    Error::allocation_failed("Host datum export workspace allocation failed")
}
pub(super) fn copy_chars(chars: &[char]) -> Result<String> {
    let mut text = String::new();
    text.try_reserve_exact(chars.iter().map(|c| c.len_utf8()).sum())
        .map_err(|_| allocation())?;
    text.extend(chars.iter().copied());
    Ok(text)
}
fn restricted() -> Error {
    Error::try_message(
        ErrorKind::Restriction,
        "Eval datum exceeds structural limit",
    )
}
fn pair_work(vm: &Vm, eval: bool, work: &mut usize) -> Result<()> {
    if eval || vm.running {
        vm.charge_work(1)?;
    }
    if eval {
        *work += 1;
        if *work > 1_048_576 {
            return Err(restricted());
        }
    }
    Ok(())
}
fn push(vm: &Vm, frames: &mut Vec<Frame>, frame: Frame) -> Result<()> {
    vm.export_workspace(0, core::mem::size_of::<Frame>())?;
    frames.try_reserve(1).map_err(|_| allocation())?;
    frames.push(frame);
    Ok(())
}

pub(super) fn export(vm: &Vm, value: &Value, eval: bool) -> Result<Datum> {
    let mut next = (value.clone(), 0);
    let mut frames = Vec::new();
    let mut path = super::printer::ActivePath::default();
    let mut work = 0;
    const CYCLE: &str = "Cyclic value cannot cross datum boundary";
    // Builders preserve left-to-right traversal and keep cdr chains at one depth.
    'visit: loop {
        let (value, depth) = next;
        if vm.running {
            vm.cancellation.check()?;
        }
        pair_work(vm, eval, &mut work)?;
        if eval && depth > 128 {
            return Err(restricted());
        }
        if depth > vm.limits.syntax_depth {
            return Err(Error::try_message(
                ErrorKind::Resource,
                "Value traversal depth exceeded",
            ));
        }
        let mut result = match &value {
            Value::Unspecified if eval => {
                return Err(Error::try_message(
                    ErrorKind::Assertion,
                    "Value has no eval datum representation",
                ));
            }
            Value::Unspecified => Datum::Unspecified,
            Value::Nil => Datum::list(Vec::new()),
            Value::Boolean(b) => Datum::Boolean(*b),
            Value::Character(c) => Datum::Character(*c),
            Value::Symbol(s) => {
                vm.export_workspace(s.len(), 64usize.saturating_add(s.len()))?;
                let mut symbol = String::new();
                symbol
                    .try_reserve_exact(s.len())
                    .map_err(|_| allocation())?;
                symbol.push_str(s);
                Datum::Symbol(symbol)
            }
            Value::Object(id) => {
                vm.export_workspace(0, 64)?;
                path.enter(*id, None, CYCLE)?;
                let result = match vm.heap.get(&value)? {
                    Object::Number(n) => Datum::Number(if vm.running {
                        crate::runtime_costs::copy_number(vm, n)?
                    } else {
                        n.try_copy()?
                    }),
                    Object::String(s, _) => {
                        vm.export_workspace(
                            s.len(),
                            64usize.saturating_add(s.len().saturating_mul(4)),
                        )?;
                        Datum::String(copy_chars(s)?)
                    }
                    Object::Bytevector(bytes, _) => {
                        vm.export_workspace(bytes.len(), 64usize.saturating_add(bytes.len()))?;
                        let mut result = Vec::new();
                        result
                            .try_reserve_exact(bytes.len())
                            .map_err(|_| allocation())?;
                        result.extend_from_slice(bytes);
                        Datum::Bytevector(result)
                    }
                    Object::Vector(values, _) => {
                        vm.export_workspace(
                            values.len(),
                            64usize.saturating_add(
                                values.len().saturating_mul(core::mem::size_of::<Datum>()),
                            ),
                        )?;
                        let mut result = Vec::new();
                        result
                            .try_reserve_exact(values.len())
                            .map_err(|_| allocation())?;
                        if let Some(first) = values.first() {
                            push(
                                vm,
                                &mut frames,
                                Frame::Vector {
                                    id: *id,
                                    at: 1,
                                    values: result,
                                    depth,
                                },
                            )?;
                            next = (first.clone(), depth + 1);
                            continue 'visit;
                        }
                        Datum::Vector(result)
                    }
                    Object::Pair(..) | Object::PagedPair => {
                        let (car, cdr, _) = vm.heap.pair_fields(&value).expect("pair fields");
                        if eval {
                            pair_work(vm, true, &mut work)?;
                        }
                        vm.export_workspace(
                            0,
                            core::mem::size_of::<Datum>()
                                .saturating_add(core::mem::size_of::<usize>()),
                        )?;
                        let mut values = Vec::new();
                        values.try_reserve_exact(1).map_err(|_| allocation())?;
                        let mut ids = Vec::new();
                        ids.try_reserve_exact(1).map_err(|_| allocation())?;
                        ids.push(*id);
                        push(
                            vm,
                            &mut frames,
                            Frame::List {
                                ids,
                                values,
                                tail: cdr,
                                dotted: false,
                                depth,
                            },
                        )?;
                        next = (car.clone(), depth + 1);
                        continue 'visit;
                    }
                    _ => {
                        return Err(Error::try_message(
                            ErrorKind::Type,
                            "Procedure/environment cannot cross datum boundary",
                        ));
                    }
                };
                path.leave(*id);
                result
            }
            _ => {
                return Err(Error::try_message(
                    ErrorKind::Type,
                    "Procedure cannot cross datum boundary",
                ));
            }
        };
        loop {
            match frames.pop() {
                None => return Ok(result),
                Some(Frame::Vector {
                    id,
                    at,
                    mut values,
                    depth,
                }) => {
                    values.push(result);
                    let Object::Vector(source, _) = vm.heap.get(&Value::Object(id))? else {
                        unreachable!()
                    };
                    if let Some(value) = source.get(at) {
                        frames.push(Frame::Vector {
                            id,
                            at: at + 1,
                            values,
                            depth,
                        });
                        next = (value.clone(), depth + 1);
                        continue 'visit;
                    }
                    path.leave(id);
                    result = Datum::Vector(values);
                }
                Some(Frame::List {
                    mut ids,
                    mut values,
                    tail,
                    dotted,
                    depth,
                }) => {
                    if dotted {
                        for id in ids.into_iter().rev() {
                            path.leave(id);
                        }
                        let tail =
                            <Box<_> as fallible_collections::FallibleBox<_>>::try_new(result)
                                .map_err(|_| allocation())?;
                        result = Datum::List(values, Some(tail));
                        continue;
                    }
                    values.push(result);
                    if let Some((car, cdr, _)) = vm.heap.pair_fields(&tail) {
                        let id = object_id(&tail)?;
                        vm.export_workspace(
                            0,
                            64usize
                                .saturating_add(core::mem::size_of::<usize>())
                                .saturating_add(core::mem::size_of::<Datum>()),
                        )?;
                        path.enter(id, None, CYCLE)?;
                        ids.try_reserve(1).map_err(|_| allocation())?;
                        values.try_reserve(1).map_err(|_| allocation())?;
                        ids.push(id);
                        pair_work(vm, eval, &mut work)?;
                        frames.push(Frame::List {
                            ids,
                            values,
                            tail: cdr,
                            dotted: false,
                            depth,
                        });
                        next = (car.clone(), depth + 1);
                        continue 'visit;
                    }
                    if tail != Value::Nil {
                        vm.export_workspace(0, core::mem::size_of::<Datum>())?;
                        frames.push(Frame::List {
                            ids,
                            values,
                            tail: Value::Nil,
                            dotted: true,
                            depth,
                        });
                        next = (tail, depth + 1);
                        continue 'visit;
                    }
                    for id in ids.into_iter().rev() {
                        path.leave(id);
                    }
                    result = Datum::List(values, None);
                }
            }
        }
    }
}
