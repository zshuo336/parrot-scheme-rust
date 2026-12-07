use super::{Action, Bundle, ErrorKind, Number, Result, Value, Vm, arity, err};
use crate::{native_work::PendingWork, runtime_costs};
use core::cmp::Ordering;

const CHUNK: usize = 64;

enum Phase {
    Validate(usize),
    Select(usize),
}

pub(crate) struct Extrema {
    pub(crate) name: &'static str,
    pub(crate) args: Bundle,
    phase: Phase,
    best: usize,
    inexact: bool,
    has_complex: bool,
}

pub(super) fn start(vm: &mut Vm, name: &'static str, args: Bundle) -> Result<Action> {
    arity(&args, 1, usize::MAX)?;
    let mut work = Extrema {
        name,
        args,
        phase: Phase::Validate(0),
        best: 0,
        inexact: false,
        has_complex: false,
    };
    if work.args.len() > CHUNK && vm.is_running() {
        return Ok(Action::Work(PendingWork::Extrema(work)));
    }
    loop {
        if let Some(winner) = work.advance(vm)? {
            return Action::return_values([winner]);
        }
    }
}

impl Extrema {
    pub(crate) fn advance(&mut self, vm: &mut Vm) -> Result<Option<Value>> {
        match self.phase {
            Phase::Validate(start) => {
                let end = start.saturating_add(CHUNK).min(self.args.len());
                for value in &self.args[start..end] {
                    vm.charge_work(1)?;
                    let number = vm.number_ref(value)?;
                    self.inexact |= matches!(number, Number::Inexact(_));
                    self.has_complex |= matches!(number, Number::Complex(_));
                }
                if end == self.args.len() {
                    // Preserve the earlier non-number error even if a complex value preceded it.
                    if self.has_complex {
                        return Err(err(ErrorKind::Assertion, "Expected real number"));
                    }
                    self.phase = Phase::Select(1);
                } else {
                    self.phase = Phase::Validate(end);
                }
            }
            Phase::Select(start) => {
                let end = start.saturating_add(CHUNK).min(self.args.len());
                let wanted = if self.name == "min" {
                    Ordering::Less
                } else {
                    Ordering::Greater
                };
                for i in start..end {
                    let next = vm.number_ref(&self.args[i])?;
                    let best = vm.number_ref(&self.args[self.best])?;
                    match runtime_costs::compare(vm, next, best)? {
                        Some(order) if order == wanted => self.best = i,
                        None => {
                            let nan = if matches!(best, Number::Inexact(v) if v.is_nan()) {
                                self.best
                            } else {
                                i
                            };
                            return Ok(Some(self.args[nan].clone()));
                        }
                        _ => {}
                    }
                }
                if end < self.args.len() {
                    self.phase = Phase::Select(end);
                } else {
                    let winner = &self.args[self.best];
                    let number = vm.number_ref(winner)?;
                    if self.inexact && number.is_exact() {
                        let float = runtime_costs::integers(vm, &[number], || Ok(number.as_f64()))?;
                        return vm.num(Number::Inexact(float)).map(Some);
                    }
                    return Ok(Some(winner.clone()));
                }
            }
        }
        Ok(None)
    }
}
