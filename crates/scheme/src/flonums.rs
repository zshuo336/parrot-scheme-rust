use crate::{Error, ErrorKind, Number, Result, heap::Value, primitives::Action, vm::Vm};
use alloc::{vec, vec::Vec};
use num_traits::ToPrimitive;

pub(crate) const NAMES: &[&str] = &[
    "flonum?",
    "real->flonum",
    "fixnum->flonum",
    "fl=?",
    "fl<?",
    "fl>?",
    "fl<=?",
    "fl>=?",
    "flinteger?",
    "flzero?",
    "flpositive?",
    "flnegative?",
    "flodd?",
    "fleven?",
    "flfinite?",
    "flinfinite?",
    "flnan?",
    "fl+",
    "fl-",
    "fl*",
    "fl/",
    "flmin",
    "flmax",
    "flabs",
    "flnumerator",
    "fldenominator",
    "flfloor",
    "flceiling",
    "fltruncate",
    "flround",
    "fldiv",
    "flmod",
    "fldiv0",
    "flmod0",
    "fldiv-and-mod",
    "fldiv0-and-mod0",
    "flexp",
    "fllog",
    "flsin",
    "flcos",
    "fltan",
    "flasin",
    "flacos",
    "flatan",
    "flsqrt",
    "flexpt",
];
fn assertion(message: &str) -> Error {
    Error::new(ErrorKind::Assertion, message)
}
pub(crate) fn call(vm: &mut Vm, name: &str, args: Vec<Value>) -> Result<Action> {
    let (min, max) = match name {
        "fl+" | "fl*" => (0, usize::MAX),
        "fl-" | "fl/" | "flmin" | "flmax" => (1, usize::MAX),
        "fl=?" | "fl<?" | "fl>?" | "fl<=?" | "fl>=?" => (2, usize::MAX),
        "flatan" | "fllog" => (1, 2),
        "flexpt" | "fldiv" | "flmod" | "fldiv0" | "flmod0" | "fldiv-and-mod"
        | "fldiv0-and-mod0" => (2, 2),
        _ => (1, 1),
    };
    if !(min..=max).contains(&args.len()) {
        return Err(Error::new(
            ErrorKind::Arity,
            "Flonum argument count mismatch",
        ));
    }
    if name == "flonum?" {
        return Ok(Action::Return(vec![Value::Boolean(matches!(
            vm.number(&args[0]),
            Ok(Number::Inexact(_))
        ))]));
    }
    if name == "real->flonum" || name == "fixnum->flonum" {
        let n = vm
            .number(&args[0])
            .map_err(|_| assertion("Expected real number"))?;
        n.real()?;
        if name == "fixnum->flonum"
            && !n
                .as_integer()
                .ok()
                .and_then(|n| n.to_i128())
                .is_some_and(|n| (-(1i128 << 60)..(1i128 << 60)).contains(&n))
        {
            return Err(assertion("Expected fixnum"));
        }
        return Ok(Action::Return(vec![vm.num(Number::Inexact(n.as_f64()))?]));
    }
    let ns = args
        .iter()
        .map(|v| match vm.number(v) {
            Ok(Number::Inexact(n)) => Ok(n),
            _ => Err(assertion("Expected flonum")),
        })
        .collect::<Result<Vec<_>>>()?;
    let op = &name[2..];
    let boolean = match op {
        "=?" | "<?" | ">?" | "<=?" | ">=?" => Some(ns.windows(2).all(|p| match op {
            "=?" => p[0] == p[1],
            "<?" => p[0] < p[1],
            ">?" => p[0] > p[1],
            "<=?" => p[0] <= p[1],
            _ => p[0] >= p[1],
        })),
        "integer?" => Some(ns[0].is_finite() && ns[0] % 1.0 == 0.0),
        "zero?" => Some(ns[0] == 0.0),
        "positive?" => Some(ns[0] > 0.0),
        "negative?" => Some(ns[0] < 0.0),
        "finite?" => Some(ns[0].is_finite()),
        "infinite?" => Some(ns[0].is_infinite()),
        "nan?" => Some(ns[0].is_nan()),
        "odd?" | "even?" => {
            if !ns[0].is_finite() || ns[0] % 1.0 != 0.0 {
                return Err(assertion("Expected integer-valued flonum"));
            }
            Some((ns[0] % 2.0 == 0.0) == (op == "even?"))
        }
        _ => None,
    };
    if let Some(b) = boolean {
        return Ok(Action::Return(vec![Value::Boolean(b)]));
    }
    let value = match op {
        "+" | "-" | "*" | "/" => {
            if ns.is_empty() {
                if op == "+" { 0.0 } else { 1.0 }
            } else if ns.len() == 1 && op == "-" {
                -ns[0]
            } else if ns.len() == 1 && op == "/" {
                1.0 / ns[0]
            } else {
                ns[1..].iter().fold(ns[0], |a, b| match op {
                    "+" => a + b,
                    "-" => a - b,
                    "*" => a * b,
                    _ => a / b,
                })
            }
        }
        "abs" => ns[0].abs(),
        "min" | "max" => {
            if ns.iter().any(|n| n.is_nan()) {
                f64::NAN
            } else {
                ns[1..].iter().fold(ns[0], |a, b| {
                    if a == 0.0 && *b == 0.0 {
                        if op == "min" && (a.is_sign_negative() || b.is_sign_negative()) {
                            -0.0
                        } else if op == "max" && (!a.is_sign_negative() || !b.is_sign_negative()) {
                            0.0
                        } else {
                            a
                        }
                    } else if (op == "min" && *b < a) || (op == "max" && *b > a) {
                        *b
                    } else {
                        a
                    }
                })
            }
        }
        "numerator" if ns[0] == 0.0 || !ns[0].is_finite() => ns[0],
        "denominator" if ns[0] == 0.0 || ns[0].is_infinite() => 1.0,
        "denominator" if ns[0].is_nan() => f64::NAN,
        "sqrt" => libm::sqrt(ns[0]),
        "exp" => libm::exp(ns[0]),
        "log" => {
            if ns.len() == 2 {
                libm::log(ns[0]) / libm::log(ns[1])
            } else {
                libm::log(ns[0])
            }
        }
        "sin" => libm::sin(ns[0]),
        "cos" => libm::cos(ns[0]),
        "tan" => libm::tan(ns[0]),
        "asin" => libm::asin(ns[0]),
        "acos" => libm::acos(ns[0]),
        "atan" => {
            if ns.len() == 2 {
                libm::atan2(ns[0], ns[1])
            } else {
                libm::atan(ns[0])
            }
        }
        "expt" => libm::pow(ns[0], ns[1]),
        "div" | "mod" | "div0" | "mod0" | "div-and-mod" | "div0-and-mod0"
            if ns[1] == 0.0 || !ns[0].is_finite() =>
        {
            let n = vm.num(Number::Inexact(f64::NAN))?;
            return Ok(Action::Return(if op.contains("and") {
                vec![n.clone(), n]
            } else {
                vec![n]
            }));
        }
        "numerator" | "denominator" => return crate::primitives::call(vm, op, args),
        _ => return crate::numeric::call(vm, op, args),
    };
    Ok(Action::Return(vec![vm.num(Number::Inexact(value))?]))
}
