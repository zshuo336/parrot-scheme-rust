use crate::{
    Error, ErrorKind, Number, Result,
    heap::{Object, Value},
    vm::Vm,
};
use alloc::{collections::BTreeSet, string::String, vec, vec::Vec};

pub(crate) const NAMES: &[&str] = &[
    "make-enumeration",
    "enum-set-universe",
    "enum-set->list",
    "enum-set-member?",
    "enum-set-subset?",
    "enum-set=?",
    "enum-set-union",
    "enum-set-intersection",
    "enum-set-difference",
    "enum-set-complement",
    "enum-set-projection",
];
pub(crate) const INTERNAL: &[&str] = &["%enum-check", "%enum-create", "%enum-index"];

fn assertion(message: &str) -> Error {
    Error::new(ErrorKind::Assertion, message)
}
fn set(vm: &Vm, value: &Value) -> Result<(Value, Vec<bool>)> {
    match vm.heap.get(value) {
        Ok(Object::Enumeration { universe, members }) => Ok((universe.clone(), members.clone())),
        _ => Err(assertion("Expected enumeration set")),
    }
}
fn symbols(vm: &Vm, universe: &Value) -> Result<Vec<String>> {
    match vm.heap.get(universe)? {
        Object::Vector(xs, _) => xs
            .iter()
            .map(|x| match x {
                Value::Symbol(s) => Ok(s.clone()),
                _ => Err(assertion("Invalid enumeration universe")),
            })
            .collect(),
        _ => Err(assertion("Invalid enumeration universe")),
    }
}
fn symbol_list(vm: &Vm, value: &Value) -> Result<Vec<String>> {
    vm.elements(value)
        .map_err(|_| assertion("Expected proper symbol list"))?
        .iter()
        .map(|x| match x {
            Value::Symbol(s) => Ok(s.clone()),
            _ => Err(assertion("Expected symbol in enumeration list")),
        })
        .collect()
}
fn subset(
    names: &[String],
    members: &[bool],
    other_names: &[String],
    other_members: &[bool],
) -> bool {
    names.iter().zip(members).all(|(name, present)| {
        !present
            || other_names
                .iter()
                .position(|n| n == name)
                .is_some_and(|i| other_members[i])
    })
}
pub(crate) fn call(vm: &mut Vm, name: &str, args: Vec<Value>) -> Result<Value> {
    let count = if matches!(
        name,
        "make-enumeration"
            | "enum-set-universe"
            | "enum-set->list"
            | "enum-set-complement"
            | "%enum-check"
    ) {
        1
    } else {
        2
    };
    if args.len() != count {
        return Err(Error::new(
            ErrorKind::Arity,
            "Enumeration argument count mismatch",
        ));
    }
    if name == "make-enumeration" {
        let mut seen = BTreeSet::new();
        let names = symbol_list(vm, &args[0])?
            .into_iter()
            .filter(|s| seen.insert(s.clone()))
            .map(Value::Symbol)
            .collect::<Vec<_>>();
        let members = vec![true; names.len()];
        let universe = vm.heap.alloc(Object::Vector(names, false))?;
        return vm.heap.alloc(Object::Enumeration { universe, members });
    }
    let index = if name == "enum-set-member?" { 1 } else { 0 };
    let (universe, members) = set(vm, &args[index])?;
    let names = symbols(vm, &universe)?;
    match name {
        "%enum-check" => Ok(args[0].clone()),
        "%enum-create" => {
            let mut members = vec![false; names.len()];
            for name in symbol_list(vm, &args[1])? {
                let i = names
                    .iter()
                    .position(|s| s == &name)
                    .ok_or_else(|| assertion("Symbol outside enumeration universe"))?;
                members[i] = true;
            }
            vm.heap.alloc(Object::Enumeration { universe, members })
        }
        "%enum-index" => {
            let index = if let Value::Symbol(s) = &args[1] {
                names.iter().position(|n| n == s)
            } else {
                None
            };
            index
                .map(|i| vm.num(Number::integer(i as i64)))
                .unwrap_or(Ok(Value::Boolean(false)))
        }
        "enum-set-member?" => Ok(Value::Boolean(if let Value::Symbol(s) = &args[0] {
            names
                .iter()
                .position(|n| n == s)
                .is_some_and(|i| members[i])
        } else {
            false
        })),
        "enum-set->list" => {
            let values = names
                .into_iter()
                .zip(members)
                .filter(|(_, present)| *present)
                .map(|(name, _)| Value::Symbol(name))
                .collect::<Vec<_>>();
            vm.list(&values, Value::Nil, true)
        }
        "enum-set-universe" => vm.heap.alloc(Object::Enumeration {
            members: vec![true; members.len()],
            universe,
        }),
        "enum-set-complement" => vm.heap.alloc(Object::Enumeration {
            universe,
            members: members.into_iter().map(|b| !b).collect(),
        }),
        _ => {
            let (other_universe, other_members) = set(vm, &args[1])?;
            let other_names = symbols(vm, &other_universe)?;
            match name {
                "enum-set-subset?" => Ok(Value::Boolean(
                    names.iter().all(|n| other_names.contains(n))
                        && subset(&names, &members, &other_names, &other_members),
                )),
                "enum-set=?" => Ok(Value::Boolean(
                    names.len() == other_names.len()
                        && names.iter().all(|n| other_names.contains(n))
                        && subset(&names, &members, &other_names, &other_members)
                        && subset(&other_names, &other_members, &names, &members),
                )),
                "enum-set-projection" => {
                    let selected = other_names
                        .iter()
                        .map(|n| {
                            names
                                .iter()
                                .position(|s| s == n)
                                .is_some_and(|i| members[i])
                        })
                        .collect();
                    vm.heap.alloc(Object::Enumeration {
                        universe: other_universe,
                        members: selected,
                    })
                }
                _ => {
                    if universe != other_universe {
                        return Err(assertion("Enumeration sets have different types"));
                    }
                    let members = members
                        .into_iter()
                        .zip(other_members)
                        .map(|(a, b)| match name {
                            "enum-set-union" => a || b,
                            "enum-set-intersection" => a && b,
                            _ => a && !b,
                        })
                        .collect();
                    vm.heap.alloc(Object::Enumeration { universe, members })
                }
            }
        }
    }
}
