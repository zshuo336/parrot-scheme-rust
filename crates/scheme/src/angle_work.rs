//! Resume exact argument reduction on the thread driving the VM.
use crate::{
    Error, Number, Result, Vm, native_work::NativeWork, primitives::Action,
    reduced_angle::ReducedAngle,
};
use alloc::boxed::Box;
use core::{
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
};
use fallible_collections::FallibleBox;

pub(crate) enum Projection {
    Real(&'static str),
    Complex(&'static str, Number),
    Polar(Number),
}

impl Projection {
    fn name(&self) -> &'static str {
        match self {
            Self::Real(name) | Self::Complex(name, _) => name,
            Self::Polar(_) => "make-polar",
        }
    }
    fn apply(&self, vm: &Vm, angle: &ReducedAngle) -> Result<Number> {
        match self {
            Self::Real("tan") => Ok(Number::Inexact(angle.tangent())),
            Self::Real(name) => Ok(Number::Inexact(angle.component(*name == "cos"))),
            Self::Complex(name, other) => {
                crate::exact_complex_trig::project(vm, name, other, angle)
            }
            Self::Polar(radius) => {
                crate::complex::project_polar(radius, angle, Some(&vm.cancellation))
            }
        }
    }

    pub fn start(self, vm: &mut Vm, angle: Number) -> Result<Action> {
        if let Some(reduced) = ReducedAngle::direct(&angle)? {
            return Action::return_values([vm.num(self.apply(vm, &reduced)?)?]);
        }
        let Number::Exact(q) = &angle else {
            unreachable!("inexact angle already handled")
        };
        // Small rationals stay on the calling stack. Inputs large enough to
        // require extended precision enter the VM's normal pending-work path.
        if !vm.is_running() || q.numer().bits().max(q.denom().bits()) <= 512 {
            let reduced = crate::arithmetic_slice::finish(ReducedAngle::reduce(
                &angle,
                vm.heap.budget.as_ref(),
                Some(&vm.cancellation),
            ))?;
            return Action::return_values([vm.num(self.apply(vm, &reduced)?)?]);
        }

        let budget = vm.heap.budget.clone();
        let token = vm.cancellation.clone();
        let future =
            async move { ReducedAngle::reduce(&angle, budget.as_ref(), Some(&token)).await };
        crate::runtime_costs::reserve(vm, 0, core::mem::size_of_val(&future) as u64)?;
        let boxed = <Box<_> as FallibleBox<_>>::try_new(future).map_err(|_| {
            Error::allocation_failed("Exact angle reduction state allocation failed")
        })?;
        let work = AngleWork {
            projection: self,
            reduction: Box::into_pin(boxed),
        };
        crate::numeric::run_work(vm, NativeWork::Angle(work))
    }
}

pub(crate) struct AngleWork {
    projection: Projection,
    reduction: Pin<Box<dyn Future<Output = Result<ReducedAngle>> + Send + Sync>>,
}

impl AngleWork {
    pub fn name(&self) -> &'static str {
        self.projection.name()
    }
    pub fn advance(&mut self, vm: &Vm) -> Result<Option<Number>> {
        vm.charge_work(0)?;
        match self
            .reduction
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            Poll::Ready(value) => self.projection.apply(vm, &value?).map(Some),
            Poll::Pending => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{ErrorKind, RunState, Vm};
    #[test]
    fn cancellation_at_a_wide_angle_resume_point_preserves_bindings() {
        let mut vm = Vm::default();
        vm.eval("(define wide (bitwise-arithmetic-shift-left 1 140000)) (define old 'untouched)")
            .unwrap();
        for expr in [
            "(sin wide)",
            "(cos (- wide))",
            "(tan wide)",
            "(make-polar 1 wide)",
            "(cos (make-rectangular wide 1))",
            "(exp (make-rectangular 1 wide))",
        ] {
            vm.start(&alloc::format!("(set! old {expr})")).unwrap();
            for _ in 0..200 {
                assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
                if vm.native_work.is_some() {
                    break;
                }
            }
            for _ in 0..16 {
                assert!(vm.native_work.is_some(), "{expr}");
                assert!(matches!(vm.run_slice(1).unwrap(), RunState::Yielded));
            }
            vm.cancellation.cancel();
            assert_eq!(vm.run_slice(1).unwrap_err().kind, ErrorKind::Cancelled);
            assert!(vm.native_work.is_none());
            assert_eq!(vm.eval("old").unwrap().values, ["untouched"]);
        }
    }
}
