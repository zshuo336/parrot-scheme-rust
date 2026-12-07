use crate::{Error, ErrorKind, Number, Result, Vm};

enum Stage {
    Multiply,
    Square,
    Finish,
    Complete,
}

pub(crate) struct ExactPower {
    exponent: u32,
    reciprocal: bool,
    factor: Number,
    result: Number,
    stage: Stage,
}

impl ExactPower {
    pub(crate) fn new(factor: Number, exponent: u32, reciprocal: bool) -> Self {
        Self {
            exponent,
            reciprocal,
            factor,
            result: Number::one(),
            stage: if exponent == 0 {
                Stage::Finish
            } else {
                Stage::Multiply
            },
        }
    }
    /// Each poll performs at most one existing bigint arithmetic operation.
    pub(crate) fn advance(&mut self, vm: &Vm) -> Result<Option<Number>> {
        vm.charge_work(0)?;
        match self.stage {
            Stage::Multiply => {
                if self.exponent & 1 != 0 {
                    self.result =
                        crate::runtime_costs::integers(vm, &[&self.result, &self.factor], || {
                            self.result
                                .calculate(&self.factor, '*', vm.limits.number_bits)
                        })?;
                }
                self.exponent >>= 1;
                self.stage = if self.exponent > 0 {
                    Stage::Square
                } else {
                    Stage::Finish
                };
                Ok(None)
            }
            Stage::Square => {
                self.factor =
                    crate::runtime_costs::integers(vm, &[&self.factor, &self.factor], || {
                        self.factor
                            .calculate(&self.factor, '*', vm.limits.number_bits)
                    })?;
                self.stage = Stage::Multiply;
                Ok(None)
            }
            Stage::Finish => {
                let result = if self.reciprocal {
                    crate::runtime_costs::integers(vm, &[&self.result], || {
                        Number::one().calculate(&self.result, '/', vm.limits.number_bits)
                    })?
                } else {
                    core::mem::replace(&mut self.result, Number::Inexact(0.0))
                };
                self.stage = Stage::Complete;
                Ok(Some(result))
            }
            Stage::Complete => Err(Error::new(
                ErrorKind::State,
                "Exact power work already completed",
            )),
        }
    }
    #[cfg(test)]
    pub(crate) fn finish(mut self, vm: &Vm) -> Result<Number> {
        loop {
            if let Some(value) = self.advance(vm)? {
                return Ok(value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ResourceLimits, RunState, resources::ResourceBudget};

    fn pending() -> Vm {
        let mut vm = Vm::default();
        vm.start("(begin (expt 2 50000) 42)").unwrap();
        for _ in 0..1000 {
            assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
            if vm.native_work.is_some() {
                return vm;
            }
        }
        panic!("expt did not schedule resumable work");
    }
    #[test]
    fn exact_power_yields_between_individual_arithmetic_steps() {
        let mut vm = pending();
        let mut steps = 0;
        while vm.native_work.is_some() {
            assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
            steps += 1;
            assert!(steps < 64);
        }
        assert!(steps > 16);
        loop {
            if let RunState::Complete(result) = vm.run_slice(1).unwrap() {
                assert_eq!(result.values, ["42"]);
                break;
            }
        }
    }
    #[test]
    fn cancellation_retires_suspended_work_and_recovers_the_same_vm() {
        let mut vm = pending();
        vm.cancellation.cancel();
        assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
        assert!(vm.native_work.is_none());
        assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    }
    #[test]
    fn suspended_work_cannot_bypass_the_shared_work_limit() {
        let mut vm = pending();
        vm.attach_budget(Some(
            ResourceBudget::new(ResourceLimits {
                allocation_bytes: 1 << 20,
                source_bytes: 0,
                snapshot_bytes: 0,
                work_units: 32,
            })
            .unwrap(),
        ));
        let error = loop {
            match vm.run_slice(1) {
                Err(error) => break error,
                Ok(RunState::Yielded) => (),
                _ => panic!("large exponent bypassed work budget"),
            }
        };
        assert_eq!(error.kind, ErrorKind::Resource);
        assert!(vm.native_work.is_none());
        assert!(vm.resources().work_units <= 32);
        assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    }
    #[test]
    fn gc_between_work_steps_preserves_the_result_and_number_limits() {
        let mut vm = pending();
        loop {
            vm.try_collect_garbage().unwrap();
            if let RunState::Complete(result) = vm.run_slice(1).unwrap() {
                assert_eq!(result.values, ["42"]);
                break;
            }
        }
        assert_eq!(
            vm.eval("(list (expt 2 -10) (expt -2 3) (expt 1+2i 3) (expt 3 0))")
                .unwrap()
                .values,
            ["(1/1024 -8 -11-2i 1)"]
        );
    }
    #[test]
    fn direct_and_scheduled_paths_share_the_same_arithmetic_state_machine() {
        let vm = Vm::default();
        for exponent in [0, 1, 2, 3, 8, 31] {
            let expected = ExactPower::new(Number::integer(2), exponent, false)
                .finish(&vm)
                .unwrap();
            let mut work = ExactPower::new(Number::integer(2), exponent, false);
            let observed = loop {
                if let Some(result) = work.advance(&vm).unwrap() {
                    break result;
                }
            };
            assert!(observed.equivalent(&expected));
            assert_eq!(work.advance(&vm).unwrap_err().kind, ErrorKind::State);
        }
    }
    fn tail_pending() -> Vm {
        let mut vm = Vm::default();
        vm.start_named(
            "power-tail.ss",
            "(define (power n) (expt n 50000)) (power 2)",
        )
        .unwrap();
        for _ in 0..1000 {
            assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
            if vm.native_work.is_some() {
                return vm;
            }
        }
        panic!("tail exponent did not schedule work");
    }
    #[test]
    fn suspended_tail_call_keeps_its_failure_trace_after_gc() {
        let mut vm = tail_pending();
        vm.try_collect_garbage().unwrap();
        vm.attach_budget(Some(
            ResourceBudget::new(ResourceLimits {
                allocation_bytes: 1 << 20,
                source_bytes: 0,
                snapshot_bytes: 0,
                work_units: 32,
            })
            .unwrap(),
        ));
        let error = loop {
            match vm.run_slice(1) {
                Err(error) => break error,
                Ok(RunState::Yielded) => (),
                _ => panic!("expected resource failure"),
            }
        };
        assert_eq!(error.kind, ErrorKind::Resource);
        assert!(
            error
                .calls
                .as_ref()
                .unwrap()
                .frames()
                .iter()
                .any(|f| f.procedure == "power")
        );
        assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    }
    #[test]
    fn suspended_tail_call_reports_the_active_primitive_and_caller_locals() {
        let mut vm = tail_pending();
        vm.try_collect_garbage().unwrap();
        let event = vm.debug_event();
        assert_eq!(event.procedure, "expt");
        assert_eq!(event.operation, "CALL expt");
        assert!(event.tail_call);
        let snapshot = vm.debug_snapshot(None);
        assert!(snapshot.frames.iter().any(|f| f.procedure == "power"));
        vm.cancel();
        assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
    }
}
