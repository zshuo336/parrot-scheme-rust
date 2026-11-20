use super::{Function, Op};
use crate::{Cancellation, Error, ErrorKind, Result};
use alloc::vec;

pub(super) fn verify(functions: &[Function], cancellation: &Cancellation) -> Result<()> {
    cancellation.check()?;
    for function in functions {
        cancellation.check()?;
        let fail = |ip: usize, message: &str| {
            let error = Error::new(ErrorKind::Verify, message);
            match function.locations.get(ip).and_then(Option::as_ref) {
                Some(span) => error.with_span(span.clone()),
                None => error,
            }
        };
        if function.code.is_empty() {
            return Err(fail(0, "Empty bytecode function"));
        }
        for (ip, op) in function.code.iter().enumerate() {
            cancellation.check()?;
            match op {
                Op::Jump(target) | Op::JumpFalse(target) if *target >= function.code.len() => {
                    return Err(fail(ip, "Jump target is outside the function"));
                }
                Op::Closure(target)
                | Op::BindValues {
                    function: target, ..
                }
                | Op::InvokeLibrary {
                    function: Some(target),
                    ..
                } if *target >= functions.len() => {
                    return Err(fail(ip, "Function reference is outside the program"));
                }
                _ => {}
            }
        }
        // 一个槽保存一组多值；合流必须具有相同槽数，槽内值数由运行时检查。
        let mut heights = vec![None; function.code.len()];
        let mut work = vec![(0, 0usize)];
        while let Some((ip, height)) = work.pop() {
            cancellation.check()?;
            if ip >= function.code.len() {
                return Err(fail(ip.saturating_sub(1), "Control falls off the function"));
            }
            if let Some(previous) = heights[ip] {
                if previous != height {
                    return Err(fail(ip, "Inconsistent stack height at control-flow join"));
                }
                continue;
            }
            heights[ip] = Some(height);
            let (required, produced, terminal) = match &function.code[ip] {
                Op::Constant(_)
                | Op::Load(_)
                | Op::Standard(_)
                | Op::Builtin(_)
                | Op::NativeHost(_)
                | Op::SyntaxPlan(_)
                | Op::Closure(_) => (0, 1, false),
                Op::Declare(_) | Op::InvokeLibrary { .. } | Op::Jump(_) => (0, 0, false),
                Op::Define(_) | Op::Initialize(_) | Op::Set(_) | Op::CaseMatch(_) => (1, 1, false),
                Op::Pop | Op::JumpFalse(_) => (1, 0, false),
                Op::Dup => (1, 2, false),
                Op::Swap => (2, 2, false),
                Op::CaseLambda(n) => (*n, 1, false),
                Op::BindValues { groups, tail, .. } => (groups.len(), 1, *tail),
                Op::Call(n, tail) => (
                    n.checked_add(1)
                        .ok_or_else(|| fail(ip, "Call operand overflow"))?,
                    1,
                    *tail,
                ),
                Op::Return => {
                    if height != 1 {
                        return Err(fail(ip, "Return requires exactly one value bundle"));
                    }
                    (1, 0, true)
                }
            };
            if height < required {
                return Err(fail(ip, "Operand stack underflow"));
            }
            if terminal {
                continue;
            }
            let next = height
                .checked_sub(required)
                .and_then(|h| h.checked_add(produced))
                .ok_or_else(|| fail(ip, "Operand stack overflow"))?;
            match function.code[ip] {
                Op::Jump(target) => work.push((target, next)),
                Op::JumpFalse(target) => {
                    work.push((target, next));
                    work.push((ip + 1, next));
                }
                _ => work.push((ip + 1, next)),
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Datum;
    use alloc::vec::Vec;
    fn rejects(code: Vec<Op>) {
        let function = Function {
            code,
            ..Default::default()
        };
        assert_eq!(
            verify(&[function], &Cancellation::default())
                .unwrap_err()
                .kind,
            ErrorKind::Verify
        );
    }
    #[test]
    fn rejects_original_invalid_stack_paths_and_jump() {
        rejects(vec![Op::Pop, Op::Return]);
        rejects(vec![Op::Jump(999)]);
        rejects(vec![Op::Constant(Datum::Boolean(true))]);
        rejects(vec![
            Op::Constant(Datum::Boolean(true)),
            Op::Constant(Datum::Boolean(true)),
            Op::Return,
        ]);
        rejects(vec![
            Op::Constant(Datum::Boolean(true)),
            Op::JumpFalse(3),
            Op::Constant(Datum::Boolean(true)),
            Op::Jump(3),
        ]);
    }
    #[test]
    fn checks_unreachable_function_operands_and_every_stack_effect() {
        rejects(vec![Op::Closure(999), Op::Return]);
        rejects(vec![
            Op::Constant(Datum::Boolean(true)),
            Op::Return,
            Op::Jump(999),
        ]);
        for op in [
            Op::Dup,
            Op::Swap,
            Op::CaseLambda(3),
            Op::Call(1, false),
            Op::Call(1, true),
            Op::Set("x".into()),
        ] {
            rejects(vec![op, Op::Return]);
        }
        rejects(vec![Op::Call(usize::MAX, false)]);
    }
}
