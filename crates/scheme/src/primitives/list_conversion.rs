use super::{Action, character, err, sequence_buffer};
use crate::gc_work::TraceSink;
use crate::heap::{Object, Value};
use crate::native_work::PendingWork;
use crate::{ErrorKind, Result, Vm};
use alloc::vec::Vec;
use num_traits::ToPrimitive;

const CHUNK: usize = 64;

pub(crate) enum Output {
    String(Vec<char>),
    Bytes(Vec<u8>),
}

pub(crate) struct ListConversion {
    input: Value,
    cursor: Value,
    slow: Value,
    length: usize,
    converting: bool,
    output: Output,
}

impl ListConversion {
    pub(super) fn start(vm: &mut Vm, input: Value, output: Output) -> Result<Action> {
        let mut work = Self {
            cursor: input.clone(),
            slow: input.clone(),
            input,
            length: 0,
            converting: false,
            output,
        };
        loop {
            if let Some(value) = work.advance(vm)? {
                return Action::return_values([value]);
            }
            if vm.is_running() {
                return Ok(Action::Work(PendingWork::ListConversion(work)));
            }
        }
    }

    pub(crate) fn name(&self) -> &'static str {
        match self.output {
            Output::String(_) => "list->string",
            Output::Bytes(_) => "u8-list->bytevector",
        }
    }

    pub(crate) fn roots(&self, sink: &mut impl TraceSink<Value>) {
        sink.push(self.input.clone());
        sink.push(self.cursor.clone());
        sink.push(self.slow.clone());
    }

    pub(crate) fn restart_after_cdr_write(&mut self) {
        self.cursor = self.input.clone();
        self.slow = self.input.clone();
        self.converting = false;
        self.length = 0;
        match &mut self.output {
            Output::String(buffer) => *buffer = Vec::new(),
            Output::Bytes(buffer) => *buffer = Vec::new(),
        }
    }

    pub(crate) fn advance(&mut self, vm: &mut Vm) -> Result<Option<Value>> {
        let shape_error = match self.output {
            Output::String(_) => ErrorKind::Type,
            Output::Bytes(_) => ErrorKind::Assertion,
        };
        let pair_at = |value: &Value| match vm.heap.get_optional(value) {
            Some(Object::Pair(car, cdr, _)) => Ok((car, cdr)),
            _ => Err(err(shape_error, "Expected proper list")),
        };
        if !self.converting {
            // Check the complete spine before any element conversion. The slower
            // cursor detects cycles without an allocation per pair.
            for _ in 0..CHUNK {
                if self.cursor == Value::Nil {
                    break;
                }
                vm.charge_work(1)?;
                let (_, next) = pair_at(&self.cursor)?;
                if self.length == 1_048_576 {
                    return Err(err(ErrorKind::Restriction, "List exceeds resource limit"));
                }
                if let Some(budget) = &vm.heap.budget {
                    budget.allocate(48)?;
                }
                self.length += 1;
                self.cursor = next.clone();
                if self.length % 2 == 0 {
                    self.slow = pair_at(&self.slow)?.1.clone();
                }
                if self.cursor == self.slow {
                    return Err(err(shape_error, "Cyclic list"));
                }
            }
            if self.cursor != Value::Nil {
                return Ok(None);
            }
            match &mut self.output {
                Output::String(buffer) => *buffer = sequence_buffer(vm, self.length)?,
                Output::Bytes(buffer) => *buffer = sequence_buffer(vm, self.length)?,
            }
            self.converting = true;
            self.cursor = self.input.clone();
            self.slow = Value::Nil;
            if self.length > CHUNK {
                return Ok(None);
            }
        }
        for _ in 0..CHUNK {
            if self.cursor == Value::Nil {
                break;
            }
            vm.charge_work(0)?;
            let (value, next) = pair_at(&self.cursor)?;
            match &mut self.output {
                Output::String(buffer) => buffer.push(character(value)?),
                Output::Bytes(buffer) => buffer.push(
                    vm.number_optional(value)
                        .ok_or_else(|| err(ErrorKind::Type, "Expected exact integer"))?
                        .integer_ref()?
                        .to_u8()
                        .ok_or_else(|| err(ErrorKind::Assertion, "Expected octet"))?,
                ),
            }
            self.cursor = next.clone();
        }
        if self.cursor != Value::Nil {
            return Ok(None);
        }
        let object = match &mut self.output {
            Output::String(buffer) => Object::String(core::mem::take(buffer), true),
            Output::Bytes(buffer) => Object::Bytevector(core::mem::take(buffer), true),
        };
        Ok(Some(vm.heap.alloc(object)?))
    }
}
