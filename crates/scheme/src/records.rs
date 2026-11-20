use crate::{
    Error, ErrorKind, Result,
    heap::{Object, Value},
    primitives::Action,
    vm::{Bundle, Vm},
};
use alloc::{string::String, vec, vec::Vec};

pub(crate) const NAMES: &[&str] = &[
    "make-record-type-descriptor",
    "record-type-descriptor?",
    "make-record-constructor-descriptor",
    "record-predicate",
    "record-accessor",
    "record-mutator",
    "record?",
    "record-rtd",
    "record-type-name",
    "record-type-parent",
    "record-type-uid",
    "record-type-generative?",
    "record-type-sealed?",
    "record-type-opaque?",
    "record-type-field-names",
    "record-field-mutable?",
    "condition-predicate",
    "condition-accessor",
];
pub(crate) const INTERNAL: &[&str] = &[
    "%rcd-rtd",
    "%rcd-parent",
    "%rcd-protocol",
    "%rtd-total",
    "%rtd-own",
    "%make-record",
    "%condition-component",
    "%standard-failure",
];
#[derive(Clone, Debug)]
pub(crate) struct RecordType {
    pub name: String,
    pub parent: Option<Value>,
    pub uid: Option<String>,
    pub sealed: bool,
    pub opaque: bool,
    pub fields: Vec<(String, bool)>,
    pub offset: usize,
}
impl RecordType {
    pub fn total(&self) -> usize {
        self.offset + self.fields.len()
    }
    pub fn bytes(&self) -> usize {
        self.name.len()
            + self.uid.as_ref().map_or(0, String::len)
            + self
                .fields
                .iter()
                .map(|(n, _)| n.len() + core::mem::size_of::<(String, bool)>())
                .sum::<usize>()
    }
}
#[derive(Clone, Debug)]
pub(crate) enum Native {
    Predicate(Value),
    Accessor(Value, usize),
    Mutator(Value, usize),
    ConditionPredicate(Value),
    ConditionAccessor(Value, Value),
}
impl Native {
    pub fn roots(&self, roots: &mut Vec<Value>) {
        match self {
            Self::Predicate(rtd)
            | Self::Accessor(rtd, _)
            | Self::Mutator(rtd, _)
            | Self::ConditionPredicate(rtd) => roots.push(rtd.clone()),
            Self::ConditionAccessor(rtd, proc) => {
                roots.push(rtd.clone());
                roots.push(proc.clone());
            }
        }
    }
    pub fn call(&self, vm: &mut Vm, args: Bundle) -> Result<Action> {
        count(
            &args,
            if matches!(self, Self::Mutator(..)) {
                2
            } else {
                1
            },
        )?;
        let result = match self {
            Self::Predicate(rtd) => Value::Boolean(matches!(vm.heap.get(&args[0]), Ok(Object::Record(actual,_)) if accepts(vm,rtd,actual))),
            Self::Accessor(rtd,index) | Self::Mutator(rtd,index) => {
                let Object::Record(actual, fields) = vm.heap.get(&args[0])?.clone() else { return Err(assertion("Expected record")); };
                if !accepts(vm,rtd,&actual) { return Err(assertion("Record has incompatible type")); }
                if matches!(self, Self::Mutator(..)) {
                    let mut fields = fields; fields[*index] = args[1].clone();
                    vm.heap.replace(&args[0], Object::Record(actual, fields))?;
                    Value::Unspecified
                } else { fields[*index].clone() }
            }
            Self::ConditionPredicate(rtd) => Value::Boolean(condition_parts(vm,&args[0]).unwrap_or_default().iter().any(|value| matches!(vm.heap.get(value), Ok(Object::Record(actual,_)) if accepts(vm,rtd,actual)))),
            Self::ConditionAccessor(rtd,proc) => {
                let component = component(vm,rtd,&args[0])?;
                return Ok(Action::Apply(proc.clone(), vec![component]));
            }
        };
        Ok(Action::Return(vec![result]))
    }
}
fn assertion(message: &str) -> Error {
    Error::new(ErrorKind::Assertion, message)
}
fn count(args: &[Value], expected: usize) -> Result<()> {
    if args.len() == expected {
        Ok(())
    } else {
        Err(assertion("Record procedure arity mismatch"))
    }
}
pub(crate) fn descriptor<'a>(vm: &'a Vm, rtd: &Value) -> Result<&'a RecordType> {
    match vm.heap.get(rtd)? {
        Object::RecordType(t) => Ok(t),
        _ => Err(assertion("Expected record type descriptor")),
    }
}
pub(crate) fn accepts(vm: &Vm, rtd: &Value, actual: &Value) -> bool {
    let mut actual = actual.clone();
    loop {
        if &actual == rtd {
            return true;
        }
        let Ok(t) = descriptor(vm, &actual) else {
            return false;
        };
        let Some(parent) = &t.parent else {
            return false;
        };
        actual = parent.clone();
    }
}
pub(crate) fn condition_parts(vm: &Vm, value: &Value) -> Result<Vec<Value>> {
    match vm.heap.get(value)? {
        Object::Condition(parts) => Ok(parts.clone()),
        Object::Record(rtd, _)
            if vm
                .condition_types
                .get("&condition")
                .is_some_and(|base| accepts(vm, base, rtd)) =>
        {
            Ok(vec![value.clone()])
        }
        _ => Err(assertion("Expected condition")),
    }
}
pub(crate) fn component(vm: &Vm, rtd: &Value, value: &Value) -> Result<Value> {
    for part in condition_parts(vm, value)? {
        if let Object::Record(actual, _) = vm.heap.get(&part)? {
            if accepts(vm, rtd, actual) {
                return Ok(part);
            }
        }
    }
    Err(assertion("Condition has no matching component"))
}
fn boolean(value: &Value) -> Result<bool> {
    if let Value::Boolean(b) = value {
        Ok(*b)
    } else {
        Err(assertion("Expected boolean"))
    }
}
fn symbol(value: &Value) -> Result<String> {
    if let Value::Symbol(name) = value {
        Ok(name.clone())
    } else {
        Err(assertion("Expected symbol"))
    }
}
pub(crate) fn make_type(vm: &mut Vm, mut t: RecordType) -> Result<Value> {
    if let Some(parent) = &t.parent {
        let parent = descriptor(vm, parent)?;
        if parent.sealed {
            return Err(assertion("Cannot extend sealed record type"));
        }
        t.offset = parent.total();
        t.opaque |= parent.opaque;
    }
    if let Some(uid) = &t.uid {
        if let Some(existing) = vm.record_uids.get(uid) {
            let old = descriptor(vm, existing)?;
            if old.parent != t.parent
                || old.sealed != t.sealed
                || old.opaque != t.opaque
                || old.fields != t.fields
            {
                return Err(assertion("Incompatible nongenerative record type"));
            }
            return Ok(existing.clone());
        }
    }
    let uid = t.uid.clone();
    let value = vm.heap.alloc(Object::RecordType(t))?;
    if let Some(uid) = uid {
        vm.record_uids.insert(uid, value.clone());
    }
    Ok(value)
}
fn make_rcd(
    vm: &mut Vm,
    rtd: Value,
    parent: Option<Value>,
    protocol: Option<Value>,
) -> Result<Value> {
    let t = descriptor(vm, &rtd)?.clone();
    let parent = if let Some(parent) = parent {
        let Object::ConstructorDescriptor {
            rtd: parent_rtd,
            protocol: parent_protocol,
            ..
        } = vm.heap.get(&parent)?
        else {
            return Err(assertion("Expected parent constructor descriptor"));
        };
        if t.parent.as_ref() != Some(parent_rtd)
            || (parent_protocol.is_some() && protocol.is_none())
        {
            return Err(assertion("Incompatible parent constructor protocol"));
        }
        Some(parent)
    } else if let Some(parent) = t.parent {
        if protocol.is_some() {
            return Err(assertion(
                "Custom child protocol requires parent descriptor",
            ));
        }
        Some(make_rcd(vm, parent, None, None)?)
    } else {
        None
    };
    if let Some(proc) = &protocol {
        crate::primitives::check_procedure(vm, proc)?;
    }
    vm.heap.alloc(Object::ConstructorDescriptor {
        rtd,
        parent,
        protocol,
    })
}
pub(crate) fn call(vm: &mut Vm, name: &str, args: Bundle) -> Result<Action> {
    let value = match name {
        "make-record-type-descriptor" => {
            count(&args, 6)?;
            let Object::Vector(fields, _) = vm.heap.get(&args[5])? else {
                return Err(assertion("Expected record field vector"));
            };
            let mut own = Vec::new();
            for field in fields {
                let parts = vm.elements(field)?;
                if parts.len() != 2 {
                    return Err(assertion("Invalid record field"));
                }
                let mutable = match symbol(&parts[0])?.as_str() {
                    "mutable" => true,
                    "immutable" => false,
                    _ => return Err(assertion("Invalid field mutability")),
                };
                own.push((symbol(&parts[1])?, mutable));
            }
            let parent = if args[1] == Value::Boolean(false) {
                None
            } else {
                Some(args[1].clone())
            };
            let uid = if args[2] == Value::Boolean(false) {
                None
            } else {
                Some(symbol(&args[2])?)
            };
            make_type(
                vm,
                RecordType {
                    name: symbol(&args[0])?,
                    parent,
                    uid,
                    sealed: boolean(&args[3])?,
                    opaque: boolean(&args[4])?,
                    fields: own,
                    offset: 0,
                },
            )?
        }
        "make-record-constructor-descriptor" => {
            count(&args, 3)?;
            make_rcd(
                vm,
                args[0].clone(),
                if args[1] == Value::Boolean(false) {
                    None
                } else {
                    Some(args[1].clone())
                },
                if args[2] == Value::Boolean(false) {
                    None
                } else {
                    Some(args[2].clone())
                },
            )?
        }
        "record-type-descriptor?" => {
            count(&args, 1)?;
            Value::Boolean(matches!(vm.heap.get(&args[0]), Ok(Object::RecordType(_))))
        }
        "record?" => {
            count(&args, 1)?;
            Value::Boolean(
                matches!(vm.heap.get(&args[0]), Ok(Object::Record(rtd,_)) if !descriptor(vm,rtd)?.opaque),
            )
        }
        "record-rtd" => {
            count(&args, 1)?;
            let Object::Record(rtd, _) = vm.heap.get(&args[0])? else {
                return Err(assertion("Expected visible record"));
            };
            if descriptor(vm, rtd)?.opaque {
                return Err(assertion("Opaque record"));
            }
            rtd.clone()
        }
        "record-predicate" | "record-accessor" | "record-mutator" => {
            count(&args, if name == "record-predicate" { 1 } else { 2 })?;
            let t = descriptor(vm, &args[0])?;
            let native = if name == "record-predicate" {
                Native::Predicate(args[0].clone())
            } else {
                let index = vm.number(&args[1])?.as_index(t.fields.len())?;
                let Some((_, mutable)) = t.fields.get(index) else {
                    return Err(assertion("Record field index out of bounds"));
                };
                if name == "record-mutator" {
                    if !mutable {
                        return Err(assertion("Immutable record field"));
                    }
                    Native::Mutator(args[0].clone(), t.offset + index)
                } else {
                    Native::Accessor(args[0].clone(), t.offset + index)
                }
            };
            vm.heap.alloc(Object::Native(native))?
        }
        "condition-predicate" | "condition-accessor" => {
            count(&args, if name == "condition-predicate" { 1 } else { 2 })?;
            descriptor(vm, &args[0])?;
            if !accepts(vm, vm.condition_types.get("&condition").unwrap(), &args[0]) {
                return Err(assertion("Expected condition type"));
            }
            let native = if name == "condition-predicate" {
                Native::ConditionPredicate(args[0].clone())
            } else {
                crate::primitives::check_procedure(vm, &args[1])?;
                Native::ConditionAccessor(args[0].clone(), args[1].clone())
            };
            vm.heap.alloc(Object::Native(native))?
        }
        "%condition-component" => {
            count(&args, 2)?;
            component(vm, &args[0], &args[1])?
        }
        "%rcd-rtd" | "%rcd-parent" | "%rcd-protocol" => {
            count(&args, 1)?;
            let Object::ConstructorDescriptor {
                rtd,
                parent,
                protocol,
            } = vm.heap.get(&args[0])?
            else {
                return Err(assertion("Expected constructor descriptor"));
            };
            match name {
                "%rcd-rtd" => rtd.clone(),
                "%rcd-parent" => parent.clone().unwrap_or(Value::Boolean(false)),
                _ => protocol.clone().unwrap_or(Value::Boolean(false)),
            }
        }
        "%make-record" => {
            count(&args, 2)?;
            let fields = vm.elements(&args[1])?;
            if fields.len() != descriptor(vm, &args[0])?.total() {
                return Err(assertion("Record constructor field count mismatch"));
            }
            vm.heap.alloc(Object::Record(args[0].clone(), fields))?
        }
        _ => {
            count(
                &args,
                if name == "record-field-mutable?" {
                    2
                } else {
                    1
                },
            )?;
            let t = descriptor(vm, &args[0])?.clone();
            match name {
                "record-type-name" => Value::Symbol(t.name),
                "record-type-parent" => t.parent.unwrap_or(Value::Boolean(false)),
                "record-type-uid" => t.uid.map(Value::Symbol).unwrap_or(Value::Boolean(false)),
                "record-type-generative?" => Value::Boolean(t.uid.is_none()),
                "record-type-sealed?" => Value::Boolean(t.sealed),
                "record-type-opaque?" => Value::Boolean(t.opaque),
                "record-field-mutable?" => {
                    let index = vm.number(&args[1])?.as_index(t.fields.len())?;
                    Value::Boolean(
                        t.fields
                            .get(index)
                            .ok_or_else(|| assertion("Field index out of bounds"))?
                            .1,
                    )
                }
                "record-type-field-names" => vm.heap.alloc(Object::Vector(
                    t.fields
                        .into_iter()
                        .map(|(name, _)| Value::Symbol(name))
                        .collect(),
                    false,
                ))?,
                "%rtd-total" => vm.num(crate::Number::integer(t.total() as i64))?,
                "%rtd-own" => vm.num(crate::Number::integer(t.fields.len() as i64))?,
                _ => {
                    return Err(Error::new(
                        ErrorKind::Unsupported,
                        "Unknown record procedure",
                    ));
                }
            }
        }
    };
    Ok(Action::Return(vec![value]))
}
