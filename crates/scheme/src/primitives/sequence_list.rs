use super::{Action, Value, Vm, bytevector, string, vector};
use crate::{Number, Result, gc_work::TraceSink, heap::Object, native_work::PendingWork};

const CHUNK: usize = 64;
const CONDITION_CHUNK: usize = 256;

pub(crate) enum Source {
    Vector,
    Condition,
    String,
    Bytevector,
    IntegerFields {
        width: usize,
        little: bool,
        signed: bool,
    },
}

pub(crate) struct SequenceList {
    kind: Source,
    source: Value,
    remaining: usize,
    paged: bool,
    tail: Value,
}

impl SequenceList {
    pub(crate) fn start(vm: &mut Vm, kind: Source, source: Value) -> Result<Action> {
        let remaining = match kind {
            Source::Vector => vector(vm, &source)?.len(),
            Source::Condition => crate::conditions::components(vm, &source)?.len(),
            Source::String => string(vm, &source)?.len(),
            Source::Bytevector => bytevector(vm, &source)?.len(),
            Source::IntegerFields { width, .. } => {
                let len = bytevector(vm, &source)?.len();
                if len % width != 0 {
                    return Err(crate::Error::try_message(
                        crate::ErrorKind::Assertion,
                        "Incomplete integer field",
                    ));
                }
                len / width
            }
        };
        let mut work = Self {
            kind,
            source,
            remaining,
            paged: remaining >= 256,
            tail: Value::Nil,
        };
        if remaining > work.chunk() && vm.is_running() {
            return Ok(Action::Work(PendingWork::SequenceList(work)));
        }
        loop {
            if let Some(value) = work.advance(vm)? {
                return Action::return_values([value]);
            }
        }
    }

    pub(crate) fn name(&self) -> &'static str {
        match self.kind {
            Source::Vector => "vector->list",
            Source::Condition => "simple-conditions",
            Source::String => "string->list",
            Source::Bytevector => "bytevector->u8-list",
            Source::IntegerFields { signed: true, .. } => "bytevector->sint-list",
            Source::IntegerFields { signed: false, .. } => "bytevector->uint-list",
        }
    }

    fn chunk(&self) -> usize {
        match self.kind {
            Source::IntegerFields { width, .. } => (256 / width).clamp(1, CHUNK),
            Source::Condition => CONDITION_CHUNK,
            _ => CHUNK,
        }
    }

    pub(crate) fn roots(&self, sink: &mut impl TraceSink<Value>) {
        sink.push(self.source.clone());
        sink.push(self.tail.clone());
    }

    pub(crate) fn advance(&mut self, vm: &mut Vm) -> Result<Option<Value>> {
        let stop = self.remaining.saturating_sub(self.chunk());
        while self.remaining > stop {
            vm.charge_work(1)?;
            let i = self.remaining - 1;
            let item = match self.kind {
                Source::Vector => vector(vm, &self.source)?[i].clone(),
                Source::Condition => crate::conditions::components(vm, &self.source)?[i].clone(),
                Source::String => Value::Character(string(vm, &self.source)?[i]),
                Source::Bytevector => {
                    let byte = bytevector(vm, &self.source)?[i];
                    vm.num(Number::integer(byte.into()))?
                }
                Source::IntegerFields {
                    width,
                    little,
                    signed,
                } => {
                    vm.charge_work((width - 1) as u64)?;
                    let bytes = bytevector(vm, &self.source)?;
                    let field = crate::bytevectors::integer(
                        bytes,
                        i * width,
                        width,
                        little,
                        signed,
                        (vm.limits.exact_bits() / 8) as usize,
                    )?;
                    vm.num(Number::Exact(num_rational::BigRational::from_integer(
                        field,
                    )))?
                }
            };
            // simple-conditions returns an immutable spine, including across slice boundaries.
            let mutable = !matches!(self.kind, Source::Condition);
            self.tail = if self.paged && mutable {
                vm.heap.sequence_pair(item, self.tail.clone())?
            } else {
                vm.heap
                    .alloc(Object::Pair(item, self.tail.clone(), mutable))?
            };
            self.remaining = i;
        }
        Ok((self.remaining == 0).then(|| self.tail.clone()))
    }
}
