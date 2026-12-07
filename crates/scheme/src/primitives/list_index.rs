use super::{Action, Value, Vm, pair};
use crate::{Result, gc_work::TraceSink, native_work::PendingWork};

const CHUNK: usize = 64;

pub(crate) struct ListIndex {
    tail: Value,
    remaining: usize,
    element: bool,
}

impl ListIndex {
    pub(super) fn start(vm: &Vm, tail: Value, remaining: usize, element: bool) -> Result<Action> {
        let mut walk = Self {
            tail,
            remaining,
            element,
        };
        if remaining > CHUNK && vm.is_running() {
            return Ok(Action::Work(PendingWork::ListIndex(walk)));
        }
        loop {
            if let Some(value) = walk.advance(vm)? {
                return Action::return_values([value]);
            }
        }
    }

    pub(crate) fn name(&self) -> &'static str {
        if self.element {
            "list-ref"
        } else {
            "list-tail"
        }
    }

    pub(crate) fn roots(&self, roots: &mut impl TraceSink<Value>) {
        roots.push(self.tail.clone());
    }

    pub(crate) fn advance(&mut self, vm: &Vm) -> Result<Option<Value>> {
        for _ in 0..self.remaining.min(CHUNK) {
            vm.charge_work(1)?;
            self.tail = pair(vm, &self.tail)?.1;
            self.remaining -= 1;
        }
        if self.remaining > 0 {
            return Ok(None);
        }
        Ok(Some(if self.element {
            pair(vm, &self.tail)?.0
        } else {
            self.tail.clone()
        }))
    }
}
