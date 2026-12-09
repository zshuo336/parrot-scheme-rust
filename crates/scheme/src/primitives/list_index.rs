use super::{Action, Value, Vm, pair};
use crate::{Error, ErrorKind, Result, gc_work::TraceSink, native_work::PendingWork};
use num_traits::{Signed, ToPrimitive};

const CHUNK: u64 = 64;

pub(crate) struct ListIndex {
    tail: Value,
    anchor: Value,
    anchor_at: u64,
    steps: u64,
    limit: u64,
    large_index: Option<Value>,
    reduction: Option<Reduction>,
    element: bool,
}

struct Reduction {
    bits: u64,
    period: u64,
    remainder: u64,
}

impl ListIndex {
    pub(super) fn start(vm: &Vm, tail: Value, index: Value, element: bool) -> Result<Action> {
        let n = vm.number_ref(&index)?.integer_ref()?;
        if n.is_negative() {
            return Err(Error::try_message(
                ErrorKind::Range,
                "Expected nonnegative list index",
            ));
        }
        let small = n.to_u64();
        let mut walk = Self {
            anchor: tail.clone(),
            tail,
            anchor_at: 0,
            steps: 0,
            limit: small.unwrap_or(u64::MAX),
            large_index: small.is_none().then_some(index),
            reduction: None,
            element,
        };
        if walk.limit > CHUNK && vm.is_running() {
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
        roots.push(self.anchor.clone());
        if let Some(index) = &self.large_index {
            roots.push(index.clone());
        }
    }

    // Limit work to one chunk even when the exact index has thousands of bits.
    fn reduce(&mut self, vm: &Vm) -> Result<()> {
        let state = self.reduction.as_mut().expect("active cycle reduction");
        let index = vm
            .number_ref(self.large_index.as_ref().expect("large index"))?
            .integer_ref()?
            .magnitude();
        for _ in 0..state.bits.min(CHUNK) {
            vm.charge_work(1)?;
            state.bits -= 1;
            let bit = u128::from(index.bit(state.bits));
            state.remainder =
                ((2 * u128::from(state.remainder) + bit) % u128::from(state.period)) as u64;
        }
        if state.bits == 0 {
            let consumed = self.steps % state.period;
            // Both residues are smaller than the period, so subtraction needs at most one wrap.
            let rest = if state.remainder >= consumed {
                state.remainder - consumed
            } else {
                state.period - (consumed - state.remainder)
            };
            self.steps = 0;
            self.limit = rest;
            self.reduction = None;
            self.large_index = None;
            self.anchor = self.tail.clone();
            self.anchor_at = 0;
        }
        Ok(())
    }

    pub(crate) fn advance(&mut self, vm: &Vm) -> Result<Option<Value>> {
        if self.reduction.is_some() {
            self.reduce(vm)?;
        } else {
            for _ in 0..CHUNK {
                if self.steps == self.limit {
                    break;
                }
                vm.charge_work(1)?;
                self.tail = pair(vm, &self.tail)?.1;
                self.steps += 1;
                if self.steps == self.limit {
                    break;
                }
                // The moving anchor detects cycles using constant space. Pair identity is
                // compared directly, so resolving an index always returns the original tail.
                if self.tail == self.anchor {
                    let period = self.steps - self.anchor_at;
                    if let Some(index) = &self.large_index {
                        self.reduction = Some(Reduction {
                            bits: vm.number_ref(index)?.integer_ref()?.magnitude().bits(),
                            period,
                            remainder: 0,
                        });
                        break;
                    }
                    self.limit = self.steps + (self.limit - self.steps) % period;
                } else if self.steps.is_power_of_two() {
                    self.anchor = self.tail.clone();
                    self.anchor_at = self.steps;
                }
            }
        }
        if self.steps < self.limit || self.reduction.is_some() {
            return Ok(None);
        }
        Ok(Some(if self.element {
            pair(vm, &self.tail)?.0
        } else {
            self.tail.clone()
        }))
    }
}
