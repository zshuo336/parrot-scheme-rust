use super::{Action, Bundle};
use crate::{
    Error, ErrorKind, Result, Vm,
    gc_work::{RootScan, TraceSink},
    heap::{Object, Value},
    native_work::PendingWork,
    vm::list_spine::{CHUNK, ListSpine},
};

enum Target {
    Vector(Bundle),
    Reverse { cursor: Option<Value>, tail: Value },
}

pub(crate) struct ListCopy {
    spine: ListSpine,
    target: Target,
}

impl ListCopy {
    pub(super) fn vector(vm: &mut Vm, input: Value) -> Result<Action> {
        Self::start(vm, input, Target::Vector(Bundle::new()))
    }

    pub(super) fn reverse(vm: &mut Vm, input: Value) -> Result<Action> {
        Self::start(
            vm,
            input,
            Target::Reverse {
                cursor: None,
                tail: Value::Nil,
            },
        )
    }

    fn start(vm: &mut Vm, input: Value, target: Target) -> Result<Action> {
        let mut work = Self {
            spine: ListSpine::new(input),
            target,
        };
        loop {
            if let Some(value) = work.advance(vm)? {
                return Action::return_values([value]);
            }
            if vm.is_running() {
                return Ok(Action::Work(PendingWork::ListCopy(work)));
            }
        }
    }

    pub(crate) fn name(&self) -> &'static str {
        match self.target {
            Target::Vector(_) => "list->vector",
            Target::Reverse { .. } => "reverse",
        }
    }

    pub(crate) fn roots(
        &self,
        roots: &mut impl TraceSink<Value>,
        scan: &mut RootScan<'_>,
    ) -> Result<()> {
        self.spine.roots(roots);
        match &self.target {
            Target::Vector(elements) => scan.copy(roots, elements)?,
            Target::Reverse { cursor, tail } => {
                if let Some(next) = cursor {
                    roots.push(next.clone());
                }
                roots.push(tail.clone());
            }
        }
        Ok(())
    }

    pub(crate) fn restart(&mut self) {
        self.spine.restart_after_cdr_write();
        match &mut self.target {
            Target::Vector(elements) => *elements = Bundle::new(),
            Target::Reverse { cursor, tail } => {
                *cursor = None;
                *tail = Value::Nil;
            }
        }
    }

    pub(crate) fn advance(&mut self, vm: &mut Vm) -> Result<Option<Value>> {
        match &mut self.target {
            Target::Vector(elements) => {
                if !self.spine.append_chunk(vm, elements)? {
                    return Ok(None);
                }
                vm.heap
                    .alloc(Object::Vector(core::mem::take(elements), true))
                    .map(Some)
            }
            Target::Reverse { cursor, tail } => {
                // Validate the entire spine before charging or allocating any output pair.
                if cursor.is_none() {
                    if !self.spine.visit_chunk(vm, |_| Ok(()))? {
                        return Ok(None);
                    }
                    *cursor = Some(self.spine.head().clone());
                    if self.spine.length() > CHUNK {
                        return Ok(None);
                    }
                }
                let next = cursor.as_mut().expect("validated reverse cursor");
                for _ in 0..CHUNK {
                    if *next == Value::Nil {
                        break;
                    }
                    vm.charge_work(1)?;
                    let Some(Object::Pair(car, cdr, _)) = vm.heap.get_optional(next) else {
                        return Err(Error::try_message(ErrorKind::Type, "Expected proper list"));
                    };
                    *next = cdr.clone();
                    *tail = vm
                        .heap
                        .alloc(Object::Pair(car.clone(), tail.clone(), true))?;
                }
                Ok((*next == Value::Nil).then(|| tail.clone()))
            }
        }
    }
}
