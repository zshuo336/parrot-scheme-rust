use crate::{
    Error, ErrorKind, Result,
    compiler::{Datum, Identifier, IdentifierBinding},
    heap::{Object, Value},
    primitives::Action,
    vm::Vm,
};
use alloc::{
    boxed::Box,
    collections::{BTreeMap, BTreeSet},
    format,
    string::String,
    vec,
    vec::Vec,
};

#[derive(Clone, Debug, Default)]
pub(crate) struct Context {
    pub bindings: BTreeMap<String, IdentifierBinding>,
    pub local_slots: BTreeSet<String>,
    pub epoch: usize,
    pub input: bool,
}
#[derive(Clone, Debug)]
pub(crate) struct Wrapped {
    pub datum: Datum,
    pub context: Context,
}
impl Wrapped {
    pub fn bytes(&self) -> usize {
        fn size(d: &Datum) -> usize {
            core::mem::size_of::<Datum>()
                + match d {
                    Datum::Identifier(id) => {
                        id.name.len() + id.key.len() + core::mem::size_of::<Identifier>()
                    }
                    Datum::Symbol(s) => s.len(),
                    Datum::List(items, tail) => {
                        items.iter().map(size).sum::<usize>() + tail.as_deref().map_or(0, size)
                    }
                    Datum::Vector(items) => items.iter().map(size).sum(),
                    Datum::Literal(d) | Datum::Constant(d) => d.write().len(),
                    _ => 0,
                }
        }
        size(&self.datum)
            + self
                .context
                .bindings
                .iter()
                .map(|(name, binding)| name.len() + format!("{binding:?}").len() + 96)
                .sum::<usize>()
            + self
                .context
                .local_slots
                .iter()
                .map(|s| s.len() + 48)
                .sum::<usize>()
    }
    pub fn roots(&self, out: &mut Vec<Value>) {
        fn visit(d: &Datum, out: &mut Vec<Value>) {
            match d {
                Datum::Embedded(v) => out.push(v.clone()),
                Datum::List(items, tail) => {
                    for item in items {
                        visit(item, out);
                    }
                    if let Some(tail) = tail {
                        visit(tail, out);
                    }
                }
                Datum::Vector(items) => {
                    for item in items {
                        visit(item, out);
                    }
                }
                _ => {}
            }
        }
        visit(&self.datum, out);
    }
}
pub(crate) const NAMES: &[&str] = &[
    "identifier?",
    "bound-identifier=?",
    "free-identifier=?",
    "syntax->datum",
    "datum->syntax",
    "generate-temporaries",
    "make-variable-transformer",
    "syntax-violation",
];
mod matching;
pub(crate) use matching::{Pattern, Plan, Template};
pub(crate) const INTERNAL: &[&str] = &["%syntax-match", "%syntax-render", "%syntax-splice"];

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    fn returned(action: Action) -> Value {
        let Action::Return(mut values) = action else {
            panic!("Expected synchronous result")
        };
        assert_eq!(values.len(), 1);
        values.remove(0)
    }
    #[test]
    fn datum_to_syntax_preserves_embedded_syntax_object_identity() {
        let mut vm = Vm::default();
        let make_id = |name: &str, slot: &str| Wrapped {
            datum: Datum::Identifier(Box::new(Identifier {
                name: name.into(),
                key: slot.into(),
                binding: IdentifierBinding::Runtime(slot.into()),
            })),
            context: Context {
                local_slots: [slot.into()].into_iter().collect(),
                epoch: 1,
                ..Default::default()
            },
        };
        let embedded = vm
            .heap
            .alloc(Object::Syntax(Box::new(make_id("x", "inner/x"))))
            .unwrap();
        let _embedded_root = vm.roots.keep(embedded.clone());
        let template = vm
            .heap
            .alloc(Object::Syntax(Box::new(make_id("k", "outer/k"))))
            .unwrap();
        let input = vm
            .list(core::slice::from_ref(&embedded), Value::Nil, true)
            .unwrap();
        let mixed = returned(call(&mut vm, "datum->syntax", vec![template, input]).unwrap());
        let items = list_elements(&mut vm, &mixed).unwrap();
        assert_eq!(items, [embedded]);
        let stripped = returned(call(&mut vm, "syntax->datum", vec![mixed]).unwrap());
        assert_eq!(
            vm.export(&stripped, 0, &mut BTreeSet::new())
                .unwrap()
                .write(),
            "(x)"
        );
    }
}
fn assertion(message: &str) -> Error {
    Error::new(ErrorKind::Assertion, message)
}
fn identifier(vm: &Vm, value: &Value) -> Result<Wrapped> {
    match vm.heap.get(value) {
        Ok(Object::Syntax(s)) if matches!(s.datum, Datum::Identifier(_)) => Ok((**s).clone()),
        _ => Err(assertion("Expected syntax identifier")),
    }
}
fn enter(active: &mut BTreeSet<usize>, v: &Value) -> Result<usize> {
    let Value::Object(id) = v else {
        return Err(assertion("Expected aggregate syntax"));
    };
    if !active.insert(*id) {
        return Err(assertion("Cyclic syntax object"));
    }
    Ok(*id)
}
fn tick(vm: &mut Vm, depth: usize) -> Result<()> {
    if depth > vm.limits.syntax_depth {
        return Err(Error::new(
            ErrorKind::Resource,
            "Syntax object depth exceeded",
        ));
    }
    vm.charge(1)
}
fn strip(vm: &mut Vm, v: &Value, depth: usize, active: &mut BTreeSet<usize>) -> Result<Value> {
    tick(vm, depth)?;
    match vm.heap.get(v).cloned() {
        Ok(Object::Syntax(s)) => strip_datum(vm, &s.datum, depth, active),
        Ok(Object::Pair(..)) => {
            let mut spine = Vec::new();
            let mut items = Vec::new();
            let mut tail = v.clone();
            while let Ok(Object::Pair(car, cdr, _)) = vm.heap.get(&tail).cloned() {
                tick(vm, depth)?;
                spine.push(enter(active, &tail)?);
                items.push(strip(vm, &car, depth + 1, active)?);
                tail = cdr;
            }
            let tail = strip(vm, &tail, depth + 1, active)?;
            for id in spine {
                active.remove(&id);
            }
            vm.list(&items, tail, true)
        }
        Ok(Object::Vector(items, _)) => {
            let id = enter(active, v)?;
            let items = items
                .iter()
                .map(|v| strip(vm, v, depth + 1, active))
                .collect::<Result<Vec<_>>>()?;
            active.remove(&id);
            vm.heap.alloc(Object::Vector(items, true))
        }
        _ => Ok(v.clone()),
    }
}
fn strip_datum(
    vm: &mut Vm,
    d: &Datum,
    depth: usize,
    active: &mut BTreeSet<usize>,
) -> Result<Value> {
    tick(vm, depth)?;
    match d {
        Datum::Embedded(v) => strip(vm, v, depth + 1, active),
        Datum::Identifier(id) => Ok(Value::Symbol(id.name.clone())),
        Datum::Symbol(name) => Ok(Value::Symbol(name.clone())),
        Datum::List(items, tail) => {
            let items = items
                .iter()
                .map(|d| strip_datum(vm, d, depth + 1, active))
                .collect::<Result<Vec<_>>>()?;
            let tail = tail
                .as_deref()
                .map(|d| strip_datum(vm, d, depth + 1, active))
                .transpose()?
                .unwrap_or(Value::Nil);
            vm.list(&items, tail, true)
        }
        Datum::Vector(items) => {
            let items = items
                .iter()
                .map(|d| strip_datum(vm, d, depth + 1, active))
                .collect::<Result<Vec<_>>>()?;
            vm.heap.alloc(Object::Vector(items, true))
        }
        _ => vm.import(&d.runtime()?, false, depth),
    }
}
fn wrap(
    vm: &mut Vm,
    v: &Value,
    template: &Wrapped,
    depth: usize,
    active: &mut BTreeSet<usize>,
) -> Result<Datum> {
    tick(vm, depth)?;
    if let Value::Symbol(name) = v {
        let Datum::Identifier(original) = &template.datum else {
            unreachable!()
        };
        let key = if original.key == original.name {
            name.clone()
        } else {
            format!("{}/{name}", original.key)
        };
        return Ok(Datum::Identifier(Box::new(Identifier {
            name: name.clone(),
            key,
            binding: template
                .context
                .bindings
                .get(name)
                .cloned()
                .unwrap_or_else(|| IdentifierBinding::Unbound(name.clone())),
        })));
    }
    Ok(match vm.heap.get(v).cloned() {
        Ok(Object::Syntax(_)) => Datum::Embedded(v.clone()),
        Ok(Object::Pair(..)) => {
            let mut spine = Vec::new();
            let mut items = Vec::new();
            let mut tail = v.clone();
            while let Ok(Object::Pair(car, cdr, _)) = vm.heap.get(&tail).cloned() {
                tick(vm, depth)?;
                spine.push(enter(active, &tail)?);
                items.push(wrap(vm, &car, template, depth + 1, active)?);
                tail = cdr;
            }
            let tail = if tail == Value::Nil {
                None
            } else {
                Some(Box::new(wrap(vm, &tail, template, depth + 1, active)?))
            };
            for id in spine {
                active.remove(&id);
            }
            Datum::List(items, tail)
        }
        Ok(Object::Vector(items, _)) => {
            let id = enter(active, v)?;
            let items = items
                .iter()
                .map(|v| wrap(vm, v, template, depth + 1, active))
                .collect::<Result<Vec<_>>>()?;
            active.remove(&id);
            Datum::Vector(items)
        }
        Ok(Object::String(s, _)) => Datum::Literal(crate::Datum::String(s.iter().collect())),
        Ok(Object::Bytevector(b, _)) => Datum::Literal(crate::Datum::Bytevector(b)),
        _ if *v == Value::Nil => Datum::List(Vec::new(), None),
        _ => Datum::Embedded(v.clone()),
    })
}
fn child(vm: &mut Vm, d: &Datum, parent: &Wrapped) -> Result<Value> {
    if let Datum::Embedded(v) = d {
        return Ok(v.clone());
    }
    vm.heap.alloc(Object::Syntax(Box::new(Wrapped {
        datum: d.clone(),
        context: parent.context.clone(),
    })))
}
pub(crate) fn list_elements(vm: &mut Vm, v: &Value) -> Result<Vec<Value>> {
    let mut out = Vec::new();
    let mut tail = v.clone();
    let mut active = BTreeSet::new();
    loop {
        tick(vm, 0)?;
        if tail == Value::Nil {
            return Ok(out);
        }
        match vm.heap.get(&tail).cloned() {
            Ok(Object::Syntax(s)) => {
                enter(&mut active, &tail)?;
                let Datum::List(items, end) = &s.datum else {
                    return Err(assertion("Expected list syntax"));
                };
                for item in items {
                    out.push(child(vm, item, &s)?);
                }
                tail = match end {
                    Some(d) => child(vm, d, &s)?,
                    None => return Ok(out),
                };
            }
            Ok(Object::Pair(car, cdr, _)) => {
                enter(&mut active, &tail)?;
                out.push(car);
                tail = cdr;
            }
            _ => return Err(assertion("Expected proper syntax list")),
        }
    }
}
fn first(vm: &mut Vm, v: &Value) -> Result<Value> {
    match vm.heap.get(v).cloned() {
        Ok(Object::Syntax(s)) => match &s.datum {
            Datum::List(items, _) => items
                .first()
                .map(|d| child(vm, d, &s))
                .unwrap_or(Ok(Value::Boolean(false))),
            _ => Ok(v.clone()),
        },
        Ok(Object::Pair(car, _, _)) => Ok(car),
        _ => Ok(v.clone()),
    }
}
pub(crate) fn call(vm: &mut Vm, name: &str, a: Vec<Value>) -> Result<Action> {
    if name == "%syntax-splice" {
        if a.len() != 1 {
            return Err(Error::new(
                ErrorKind::Arity,
                "Syntax splice requires one argument",
            ));
        }
        let items = list_elements(vm, &a[0]).map_err(|mut e| {
            if e.kind == ErrorKind::Assertion {
                e.kind = ErrorKind::Syntax;
            }
            e
        })?;
        return Ok(Action::Return(vec![vm.list(&items, Value::Nil, true)?]));
    }
    if INTERNAL.contains(&name) {
        return matching::call(vm, name, a);
    }
    let (min, max) = match name {
        "syntax-violation" => (3, 4),
        "datum->syntax" | "free-identifier=?" | "bound-identifier=?" => (2, 2),
        _ => (1, 1),
    };
    if a.len() < min || a.len() > max {
        return Err(Error::new(
            ErrorKind::Arity,
            "Syntax procedure argument count mismatch",
        ));
    }
    let v = match name {
        "identifier?" => Value::Boolean(identifier(vm, &a[0]).is_ok()),
        "free-identifier=?" | "bound-identifier=?" => {
            let left = identifier(vm, &a[0])?;
            let right = identifier(vm, &a[1])?;
            let (Datum::Identifier(x), Datum::Identifier(y)) = (&left.datum, &right.datum) else {
                unreachable!()
            };
            Value::Boolean(if name == "bound-identifier=?" {
                x.name == y.name
                    && left.context.input == right.context.input
                    && x.key == y.key
                    && (x.key == x.name || left.context.epoch == right.context.epoch)
            } else {
                let local = |context: &Context, binding: &IdentifierBinding| matches!(binding,IdentifierBinding::Runtime(slot) if context.local_slots.contains(slot));
                x.binding == y.binding
                    && (!local(&left.context, &x.binding) && !local(&right.context, &y.binding)
                        || left.context.epoch == right.context.epoch)
            })
        }
        "syntax->datum" => strip(vm, &a[0], 0, &mut BTreeSet::new())?,
        "datum->syntax" => {
            let template = identifier(vm, &a[0])?;
            if matches!(vm.heap.get(&a[1]), Ok(Object::Syntax(_))) {
                a[1].clone()
            } else {
                let datum = wrap(vm, &a[1], &template, 0, &mut BTreeSet::new())?;
                vm.heap.alloc(Object::Syntax(Box::new(Wrapped {
                    datum,
                    context: template.context,
                })))?
            }
        }
        "generate-temporaries" => {
            let items = list_elements(vm, &a[0])?;
            let mut result = Vec::new();
            for _ in items {
                vm.syntax_temporary = vm
                    .syntax_temporary
                    .checked_add(1)
                    .ok_or_else(|| Error::new(ErrorKind::Resource, "Syntax identity exhausted"))?;
                let name = format!("temporary-{}", vm.syntax_temporary);
                result.push(vm.heap.alloc(Object::Syntax(Box::new(Wrapped {
                    datum: Datum::Identifier(Box::new(Identifier {
                        name: name.clone(),
                        key: name.clone(),
                        binding: IdentifierBinding::Unbound(name),
                    })),
                    context: Context::default(),
                })))?);
            }
            vm.list(&result, Value::Nil, true)?
        }
        "make-variable-transformer" => {
            crate::primitives::check_procedure(vm, &a[0])?;
            vm.heap.alloc(Object::VariableTransformer(a[0].clone()))?
        }
        "syntax-violation" => {
            let mut who = a[0].clone();
            if !(who == Value::Boolean(false)
                || matches!(who, Value::Symbol(_))
                || matches!(vm.heap.get(&who), Ok(Object::String(..))))
                || !matches!(vm.heap.get(&a[1]), Ok(Object::String(..)))
            {
                return Err(assertion("Invalid syntax-violation who or message"));
            }
            if who == Value::Boolean(false) {
                let candidate = first(vm, &a[2])?;
                if let Ok(s) = identifier(vm, &candidate) {
                    if let Datum::Identifier(id) = s.datum {
                        who = Value::Symbol(id.name);
                    }
                }
            }
            let syntax = vm.condition(
                "&syntax",
                vec![
                    a[2].clone(),
                    a.get(3).cloned().unwrap_or(Value::Boolean(false)),
                ],
            )?;
            let message = vm.condition("&message", vec![a[1].clone()])?;
            let mut parts = vec![syntax, message];
            if who != Value::Boolean(false) {
                parts.push(vm.condition("&who", vec![who])?);
            }
            let condition = vm.heap.alloc(Object::Condition(parts))?;
            return Ok(Action::RaiseCoded(condition, ErrorKind::Syntax));
        }
        _ => return Err(Error::new(ErrorKind::State, "Unknown syntax procedure")),
    };
    Ok(Action::Return(vec![v]))
}
