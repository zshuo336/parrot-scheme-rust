use crate::{
    Error, ErrorKind, Result, Vm,
    gc_work::TraceSink,
    heap::{Object, Value},
    native_work::PendingWork,
    primitives::Action,
};
use alloc::vec::Vec;

const BLOCK: usize = 256;

enum Phase {
    Count,
    Initialize,
    Copy,
}
enum Data {
    Text(Vec<char>),
    Bytes(Vec<u8>),
}

pub(crate) struct ChunkJoin {
    head: Value,
    cursor: Value,
    slow: Value,
    nodes: usize,
    total: usize,
    end: usize,
    copied: usize,
    result: Data,
    phase: Phase,
}

fn pair(vm: &Vm, cursor: &Value) -> Result<(Value, Value)> {
    vm.heap.get(cursor)?;
    match vm.heap.pair_fields(cursor) {
        Some((chunk, next, _)) => Ok((chunk.clone(), next)),
        _ => Err(Error::try_message(ErrorKind::Type, "Expected proper list")),
    }
}

fn invalid() -> Error {
    Error::try_message(ErrorKind::Assertion, "Invalid custom read chunk")
}

impl ChunkJoin {
    pub(crate) fn start(vm: &mut Vm, head: Value, textual: bool) -> Result<Action> {
        let result = if textual {
            Data::Text(Vec::new())
        } else {
            Data::Bytes(Vec::new())
        };
        let mut work = Self {
            cursor: head.clone(),
            slow: head.clone(),
            head,
            nodes: 0,
            total: 0,
            end: 0,
            copied: 0,
            result,
            phase: Phase::Count,
        };
        if vm.is_running() && work.cursor != Value::Nil {
            return Ok(Action::Work(PendingWork::ChunkJoin(work)));
        }
        loop {
            if let Some(value) = work.advance(vm)? {
                return Action::return_values([value]);
            }
        }
    }

    pub(crate) fn roots(&self, sink: &mut impl TraceSink<Value>) {
        sink.push(self.head.clone());
        sink.push(self.cursor.clone());
        sink.push(self.slow.clone());
    }

    pub(crate) fn advance(&mut self, vm: &mut Vm) -> Result<Option<Value>> {
        match self.phase {
            Phase::Count => {
                for _ in 0..64 {
                    if self.cursor == Value::Nil {
                        let reserve = match &mut self.result {
                            Data::Text(data) => data.try_reserve_exact(self.total),
                            Data::Bytes(data) => data.try_reserve_exact(self.total),
                        };
                        reserve.map_err(|_| {
                            Error::allocation_failed("Custom read result allocation failed")
                        })?;
                        self.cursor = core::mem::replace(&mut self.head, Value::Nil);
                        self.slow = Value::Nil;
                        self.end = self.total;
                        self.phase = Phase::Initialize;
                        break;
                    }
                    vm.charge_work(1)?;
                    if self.nodes >= 1_048_576 {
                        return Err(Error::try_message(
                            ErrorKind::Type,
                            "List exceeds implementation limit",
                        ));
                    }
                    let (chunk, next) = pair(vm, &self.cursor)?;
                    let len = match (&self.result, vm.heap.get(&chunk)?) {
                        (Data::Text(_), Object::String(s, _)) => s.len(),
                        (Data::Bytes(_), Object::Bytevector(b, _)) => b.len(),
                        _ => return Err(invalid()),
                    };
                    if len > vm.limits.heap_bytes / size_of::<u32>() - self.total {
                        return Err(Error::try_message(
                            ErrorKind::Resource,
                            "Custom read exceeds heap limit",
                        ));
                    }
                    self.total += len;
                    self.cursor = next;
                    self.nodes += 1;
                    if self.nodes % 2 == 0 {
                        self.slow = pair(vm, &self.slow)?.1;
                    }
                    if self.cursor == self.slow && self.cursor != Value::Nil {
                        return Err(Error::try_message(ErrorKind::Type, "Cyclic list"));
                    }
                }
            }
            Phase::Initialize => {
                let ready = match &mut self.result {
                    Data::Text(s) => grow(vm, s, self.total, '\0')?,
                    Data::Bytes(b) => grow(vm, b, self.total, 0)?,
                };
                if ready {
                    self.phase = Phase::Copy;
                }
            }
            Phase::Copy if self.cursor == Value::Nil => {
                if self.end != 0 || self.nodes != 0 {
                    return Err(invalid());
                }
                let object = match &mut self.result {
                    Data::Text(s) => Object::String(core::mem::take(s), true),
                    Data::Bytes(b) => Object::Bytevector(core::mem::take(b), true),
                };
                return Ok(Some(vm.heap.alloc(object)?));
            }
            Phase::Copy => {
                if self.nodes == 0 {
                    return Err(invalid());
                }
                let (chunk, next) = pair(vm, &self.cursor)?;
                let (n, finished) = match (&mut self.result, vm.heap.get(&chunk)?) {
                    (Data::Text(dst), Object::String(src, _)) => {
                        copy_tail(vm, dst, src, self.copied, self.end)?
                    }
                    (Data::Bytes(dst), Object::Bytevector(src, _)) => {
                        copy_tail(vm, dst, src, self.copied, self.end)?
                    }
                    _ => return Err(invalid()),
                };
                self.end -= n;
                if finished {
                    self.copied = 0;
                    self.nodes -= 1;
                    self.cursor = next;
                } else {
                    self.copied += n;
                }
            }
        }
        Ok(None)
    }
}

fn grow<T: Copy>(vm: &Vm, data: &mut Vec<T>, total: usize, fill: T) -> Result<bool> {
    let n = BLOCK.min(total - data.len());
    vm.charge_work(n as u64)?;
    data.resize(data.len() + n, fill);
    Ok(data.len() == total)
}

// The reader conses chunks in reverse order. Fill the reserved result from its end.
fn copy_tail<T: Copy>(
    vm: &Vm,
    dst: &mut [T],
    src: &[T],
    copied: usize,
    end: usize,
) -> Result<(usize, bool)> {
    let left = src.len().checked_sub(copied).ok_or_else(invalid)?;
    if left > end {
        return Err(invalid());
    }
    let n = left.min(BLOCK);
    vm.charge_work(n.max(1) as u64)?;
    dst[end - n..end].copy_from_slice(&src[left - n..left]);
    Ok((n, n == left))
}
