use super::{Action, bytevector};
use crate::{
    Error, Result, Vm,
    heap::{Object, Value},
    native_work::PendingWork,
};
use alloc::vec::Vec;

pub(crate) struct BytevectorCopy {
    pub(crate) source: Value,
    bytes: Vec<u8>,
}

impl BytevectorCopy {
    const BLOCK: usize = 256;

    pub(crate) fn start(vm: &mut Vm, source: Value) -> Result<Action> {
        let len = bytevector(vm, &source)?.len();
        vm.check_allocation(len, 1)?;
        vm.charge_work(len as u64)?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(len)
            .map_err(|_| Error::allocation_failed("Bytevector copy allocation failed"))?;
        let mut work = Self { source, bytes };
        if len > Self::BLOCK && vm.is_running() {
            return Ok(Action::Work(PendingWork::BytevectorCopy(work)));
        }
        loop {
            if let Some(value) = work.advance(vm)? {
                return Action::return_values([value]);
            }
        }
    }

    pub(crate) fn advance(&mut self, vm: &mut Vm) -> Result<Option<Value>> {
        let source = bytevector(vm, &self.source)?;
        let start = self.bytes.len();
        let end = start.saturating_add(Self::BLOCK).min(source.len());
        for chunk in source[start..end].chunks(16) {
            vm.charge_work(0)?;
            self.bytes.extend_from_slice(chunk);
        }
        if end == source.len() {
            let value = vm
                .heap
                .alloc(Object::Bytevector(core::mem::take(&mut self.bytes), true))?;
            Ok(Some(value))
        } else {
            Ok(None)
        }
    }
}
