use super::{Action, sequence_buffer, string};
use crate::{
    Result, Vm,
    heap::{Object, Value},
    native_work::PendingWork,
};
use alloc::vec::Vec;
use core::ops::Range;

pub(crate) struct StringCopy {
    pub(crate) source: Value,
    pub(crate) name: &'static str,
    remaining: Range<usize>,
    result: Vec<char>,
}

impl StringCopy {
    const BLOCK: usize = 256;

    pub(crate) fn start(
        vm: &mut Vm,
        source: Value,
        name: &'static str,
        range: Range<usize>,
    ) -> Result<Action> {
        let len = range.len();
        let result = sequence_buffer(vm, len)?;
        let mut work = Self {
            source,
            name,
            remaining: range,
            result,
        };
        if len > Self::BLOCK && vm.is_running() {
            return Ok(Action::Work(PendingWork::StringCopy(work)));
        }
        loop {
            if let Some(value) = work.advance(vm)? {
                return Action::return_values([value]);
            }
        }
    }

    pub(crate) fn advance(&mut self, vm: &mut Vm) -> Result<Option<Value>> {
        if !self.remaining.is_empty() {
            vm.charge_work(0)?;
            let stop = self.remaining.start + self.remaining.len().min(Self::BLOCK);
            let source = string(vm, &self.source)?;
            self.result
                .extend_from_slice(&source[self.remaining.start..stop]);
            self.remaining.start = stop;
        }
        if self.remaining.is_empty() {
            let chars = core::mem::take(&mut self.result);
            return vm.heap.alloc(Object::String(chars, true)).map(Some);
        }
        Ok(None)
    }
}
