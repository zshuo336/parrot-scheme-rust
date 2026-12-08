use super::Action;
use crate::{
    Error, Result, Vm,
    heap::{Object, Value},
    native_work::PendingWork,
};
use alloc::vec::Vec;
use triomphe::Arc;

pub(crate) struct SymbolText {
    name: Arc<str>,
    offset: usize,
    scalars: usize,
    output: Option<Vec<char>>,
}

impl SymbolText {
    const BLOCK: usize = 256;

    pub(super) fn start(vm: &mut Vm, name: Arc<str>) -> Result<Action> {
        vm.charge_work(name.len().div_ceil(4) as u64)?;
        let mut work = Self {
            name,
            offset: 0,
            scalars: 0,
            output: None,
        };
        if work.name.len() > Self::BLOCK && vm.is_running() {
            return Ok(Action::Work(PendingWork::SymbolText(work)));
        }
        loop {
            if let Some(value) = work.advance(vm)? {
                return Action::return_values([value]);
            }
        }
    }

    pub(crate) fn advance(&mut self, vm: &mut Vm) -> Result<Option<Value>> {
        vm.charge_work(0)?;
        let mut end = self.offset + (self.name.len() - self.offset).min(Self::BLOCK);
        while !self.name.is_char_boundary(end) {
            end -= 1;
        }
        let chunk = &self.name[self.offset..end];
        self.offset = end;
        if let Some(output) = &mut self.output {
            output.extend(chunk.chars());
            if end == self.name.len() {
                return vm
                    .heap
                    .alloc(Object::String(core::mem::take(output), false))
                    .map(Some);
            }
        } else {
            self.scalars += chunk.chars().count();
            if end == self.name.len() {
                vm.charge_work((self.scalars - self.name.len().div_ceil(4)) as u64)?;
                vm.check_allocation(self.scalars, core::mem::size_of::<char>())?;
                let mut chars = Vec::new();
                chars
                    .try_reserve_exact(self.scalars)
                    .map_err(|_| Error::allocation_failed("Symbol string allocation failed"))?;
                self.output = Some(chars);
                self.offset = 0;
            }
        }
        Ok(None)
    }
}
