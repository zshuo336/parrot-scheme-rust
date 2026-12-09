use super::{Action, Bundle, Error, ErrorKind, Result, Value, Vm, arity, character, relation};
use crate::native_work::PendingWork;
use alloc::vec::IntoIter;

pub(crate) struct CharacterComparison {
    pub(crate) name: &'static str,
    pub(crate) remaining: IntoIter<Value>,
    previous: Option<char>,
    matches: bool,
}

const CHUNK: usize = 64;

pub(crate) fn start(vm: &Vm, name: &'static str, args: Bundle) -> Result<Action> {
    if name.starts_with("char-ci") && args.len() < 2 {
        return Err(Error::try_message(
            ErrorKind::Arity,
            "Unicode argument count mismatch",
        ));
    }
    arity(&args, 2, usize::MAX)?;
    let mut work = CharacterComparison {
        name,
        remaining: args.into_iter(),
        previous: None,
        matches: true,
    };
    if vm.is_running() && work.remaining.len() > CHUNK {
        return Ok(Action::Work(PendingWork::CharacterComparison(work)));
    }
    loop {
        if let Some(value) = work.advance(vm)? {
            return Action::return_values([value]);
        }
    }
}

impl CharacterComparison {
    pub(crate) fn advance(&mut self, vm: &Vm) -> Result<Option<Value>> {
        let folded = self.name.starts_with("char-ci");
        for arg in self.remaining.by_ref().take(CHUNK) {
            vm.charge_work(u64::from(!folded))?;
            let current = if folded {
                crate::unicode::folded_character(&arg)?
            } else {
                character(&arg)?
            };
            if let Some(previous) = self.previous {
                self.matches &= relation(self.name, Some(previous.cmp(&current)));
            }
            self.previous = Some(current);
        }
        Ok((self.remaining.len() == 0).then_some(Value::Boolean(self.matches)))
    }
}
