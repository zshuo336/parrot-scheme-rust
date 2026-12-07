use super::{Action, Number, Value, Vm};
use crate::{
    Error, ErrorKind, Result, gc_work::TraceSink, heap::Object, native_work::PendingWork,
    vm::list_spine::CHUNK,
};

pub(crate) struct ListShape {
    head: Value,
    fast: Value,
    slow: Value,
    length: i64,
    predicate: bool,
}

impl ListShape {
    pub(super) fn start(vm: &mut Vm, tail: Value, predicate: bool) -> Result<Action> {
        let mut walk = Self {
            head: tail.clone(),
            fast: tail.clone(),
            slow: tail,
            length: 0,
            predicate,
        };
        loop {
            if let Some(value) = walk.advance(vm)? {
                return Action::return_values([value]);
            }
            if vm.is_running() {
                return Ok(Action::Work(PendingWork::ListShape(walk)));
            }
        }
    }

    pub(crate) fn name(&self) -> &'static str {
        if self.predicate { "list?" } else { "length" }
    }

    pub(crate) fn roots(&self, sink: &mut impl TraceSink<Value>) {
        for cursor in [&self.head, &self.fast, &self.slow] {
            if let Value::Object(slot) = cursor {
                sink.push(Value::Object(*slot));
            }
        }
    }

    pub(crate) fn restart_after_cdr_write(&mut self) {
        self.fast = self.head.clone();
        self.slow = self.head.clone();
        self.length = 0;
    }

    pub(crate) fn advance(&mut self, vm: &mut Vm) -> Result<Option<Value>> {
        for _ in 0..CHUNK / 2 {
            for _ in 0..2 {
                let Some(next) = read_cdr(vm, &self.fast)? else {
                    return self.finish(vm, self.fast == Value::Nil);
                };
                self.fast = next;
                self.length += 1;
            }
            self.slow = read_cdr(vm, &self.slow)?.expect("slow cursor is on the traversed prefix");
            if self.fast == self.slow {
                return self.finish(vm, false);
            }
        }
        if self.fast == Value::Nil {
            return self.finish(vm, true);
        }
        Ok(None)
    }

    fn finish(&self, vm: &mut Vm, proper: bool) -> Result<Option<Value>> {
        if self.predicate {
            Ok(Some(Value::Boolean(proper)))
        } else if proper {
            Ok(Some(vm.num(Number::integer(self.length))?))
        } else {
            Err(Error::try_message(ErrorKind::Type, "Expected proper list"))
        }
    }
}

fn read_cdr(vm: &Vm, cursor: &Value) -> Result<Option<Value>> {
    if let Some(Object::Pair(_, tail, _)) = vm.heap.get_optional(cursor) {
        vm.charge_work(1)?;
        Ok(Some(tail.clone()))
    } else {
        Ok(None)
    }
}
