use crate::{
    Error, ErrorKind, Result,
    heap::{Object, Value},
    primitives::Action,
    vm::Vm,
};
use alloc::{string::String, vec, vec::Vec};

pub(crate) const NAMES: &[&str] = &["command-line"];

pub(crate) fn validate(arguments: &[String]) -> Result<()> {
    if arguments.is_empty()
        || arguments.len() > 4096
        || arguments
            .iter()
            .map(|s| s.chars().map(char::len_utf16).sum::<usize>())
            .try_fold(0usize, usize::checked_add)
            .is_none_or(|size| size > 1_048_576)
    {
        return Err(Error::new(
            ErrorKind::Range,
            "Invalid program argument context",
        ));
    }
    Ok(())
}

pub(crate) fn call(vm: &mut Vm, arguments: Vec<Value>) -> Result<Action> {
    if !arguments.is_empty() {
        return Err(Error::new(
            ErrorKind::Arity,
            "command-line takes no arguments",
        ));
    }
    let mut values = Vec::new();
    for argument in vm.command_line.clone() {
        values.push(
            vm.heap
                .alloc(Object::String(argument.chars().collect(), true))?,
        );
    }
    let value = vm.list(&values, Value::Nil, true)?;
    Ok(Action::Return(vec![value]))
}
