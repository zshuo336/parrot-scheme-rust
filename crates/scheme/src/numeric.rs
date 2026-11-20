use crate::{Error, ErrorKind, Number, Result, heap::Value, primitives::Action, vm::Vm};
use alloc::{vec, vec::Vec};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

pub(crate) const NAMES: &[&str] = &[
    "floor",
    "ceiling",
    "truncate",
    "round",
    "rationalize",
    "div",
    "mod",
    "div0",
    "mod0",
    "div-and-mod",
    "div0-and-mod0",
    "gcd",
    "lcm",
    "expt",
    "sqrt",
    "exp",
    "log",
    "sin",
    "cos",
    "tan",
    "asin",
    "acos",
    "atan",
    "finite?",
    "infinite?",
    "nan?",
];
fn assertion(message: &str) -> Error {
    Error::new(ErrorKind::Assertion, message)
}
pub(crate) fn exact(n: &Number) -> Result<BigRational> {
    match n {
        Number::Exact(n) => Ok(n.clone()),
        Number::Inexact(n) => {
            BigRational::from_float(*n).ok_or_else(|| assertion("Expected finite real number"))
        }
        Number::Complex(_) => Err(assertion("Expected real number")),
    }
}
fn rounded(n: &BigRational, mode: &str) -> BigInt {
    let mut q = n.numer() / n.denom();
    let r = n.numer() % n.denom();
    if mode == "floor" && r.is_negative() {
        q -= 1;
    }
    if mode == "ceiling" && r.is_positive() {
        q += 1;
    }
    if mode == "round" {
        let twice = r.abs() << 1usize;
        if twice > *n.denom() || twice == *n.denom() && q.bit(0) {
            q += n.numer().signum();
        }
    }
    q
}
fn inexact(n: BigRational, yes: bool) -> Number {
    let n = Number::Exact(n);
    if yes { Number::Inexact(n.as_f64()) } else { n }
}
fn gcd(mut a: BigInt, mut b: BigInt) -> BigInt {
    while !b.is_zero() {
        let r = a % &b;
        a = b;
        b = r;
    }
    a.abs()
}
fn rationalize(x: &Number, t: &Number) -> Result<Number> {
    let approx = matches!(x, Number::Inexact(_)) || matches!(t, Number::Inexact(_));
    let special_x = matches!(x,Number::Inexact(n) if !n.is_finite());
    let special_t = matches!(t,Number::Inexact(n) if !n.is_finite());
    if special_x || special_t {
        return Ok(Number::Inexact(
            if matches!(x,Number::Inexact(n) if n.is_nan())
                || matches!(t,Number::Inexact(n) if n.is_nan())
                || special_x && special_t
            {
                f64::NAN
            } else if special_t {
                0.0
            } else {
                x.as_f64()
            },
        ));
    }
    let x = exact(x)?;
    let t = exact(t)?.abs();
    let mut lo = &x - &t;
    let mut hi = &x + &t;
    let negative = hi.is_negative();
    if negative {
        let old = lo;
        lo = -hi;
        hi = -old;
    }
    let mut n = if !lo.is_positive() && !hi.is_negative() {
        BigRational::zero()
    } else {
        let mut prefix = Vec::new();
        let mut result = loop {
            if prefix.len() > 16384 {
                return Err(Error::new(
                    ErrorKind::Resource,
                    "Rationalize continued fraction limit exceeded",
                ));
            }
            let lower = lo.to_integer();
            let upper = hi.to_integer();
            if lo.is_integer() {
                break lo;
            }
            if lower != upper {
                break BigRational::from_integer(lower + 1);
            }
            let whole = BigRational::from_integer(lower.clone());
            prefix.push(lower);
            let next = (&hi - &whole).recip();
            hi = (&lo - whole).recip();
            lo = next;
        };
        for p in prefix.into_iter().rev() {
            result = BigRational::from_integer(p) + result.recip();
        }
        result
    };
    if negative {
        n = -n;
    }
    Ok(inexact(n, approx))
}
pub(crate) fn scale(n: &BigRational, shift: i64) -> BigRational {
    if shift >= 0 {
        BigRational::new(n.numer() << shift as usize, n.denom().clone())
    } else {
        BigRational::new(n.numer().clone(), n.denom() << (-shift) as usize)
    }
}
pub(crate) fn log_positive(n: &Number) -> f64 {
    if let Number::Exact(n) = n {
        if n.is_positive() {
            if (n.numer() << 1usize) >= *n.denom() && *n.numer() <= (n.denom() << 1usize) {
                return libm::log1p(Number::Exact(n - BigRational::one()).as_f64());
            }
            let shift = n.numer().bits() as i64 - n.denom().bits() as i64;
            return libm::log(Number::Exact(scale(n, -shift)).as_f64())
                + (shift as f64) * core::f64::consts::LN_2;
        }
    }
    libm::log(n.as_f64())
}
pub(crate) fn atan2(y: &Number, x: &Number) -> f64 {
    if [y, x]
        .iter()
        .any(|n| matches!(n,Number::Inexact(v) if !v.is_finite()))
    {
        let finite = |n: &Number| {
            if let Number::Exact(r) = n {
                Number::Exact(BigRational::from_integer(r.numer().signum())).as_f64()
            } else {
                n.as_f64()
            }
        };
        return libm::atan2(finite(y), finite(x));
    }
    let ns = [y, x];
    let n = ns
        .iter()
        .map(|n| exact(n).expect("finite real operands"))
        .collect::<Vec<_>>();
    let shift = n
        .iter()
        .filter(|n| !n.is_zero())
        .map(|n| n.numer().bits() as i64 - n.denom().bits() as i64)
        .max()
        .unwrap_or(0);
    let scaled = n
        .iter()
        .zip(ns)
        .map(|(n, original)| {
            if n.is_zero() {
                original.as_f64()
            } else {
                Number::Exact(scale(n, -shift)).as_f64()
            }
        })
        .collect::<Vec<_>>();
    libm::atan2(scaled[0], scaled[1])
}
pub(crate) fn call(vm: &mut Vm, name: &str, args: Vec<Value>) -> Result<Action> {
    let (min, max) = match name {
        "gcd" | "lcm" => (0, usize::MAX),
        "atan" | "log" => (1, 2),
        "rationalize" | "expt" | "div" | "mod" | "div0" | "mod0" | "div-and-mod"
        | "div0-and-mod0" => (2, 2),
        _ => (1, 1),
    };
    if !(min..=max).contains(&args.len()) {
        return Err(Error::new(
            ErrorKind::Arity,
            "Numeric argument count mismatch",
        ));
    }
    let ns = args
        .iter()
        .map(|v| {
            vm.number(v).map_err(|error| {
                if name == "expt" && error.kind == ErrorKind::Type {
                    assertion("Expected number")
                } else {
                    error
                }
            })
        })
        .collect::<Result<Vec<_>>>()?;
    if !matches!(
        name,
        "expt" | "sqrt" | "exp" | "log" | "sin" | "cos" | "tan" | "asin" | "acos" | "atan"
    ) || name == "atan" && ns.len() == 2
    {
        for n in &ns {
            n.real()?;
        }
    }
    if name == "log" && ns.iter().any(|n| n.is_exact() && n.is_zero()) {
        return Err(assertion("Logarithm of exact zero"));
    }
    if name == "expt" && ns[0].is_zero() {
        let result = if ns[1].is_zero() {
            if ns.iter().all(Number::is_exact) {
                Number::one()
            } else {
                Number::Inexact(1.0)
            }
        } else if ns[1].parts().0.compare(&Number::integer(0)) == Some(core::cmp::Ordering::Greater)
        {
            if ns[0].is_exact() {
                Number::integer(0)
            } else {
                Number::Inexact(0.0)
            }
        } else {
            return Err(Error::new(
                ErrorKind::Unsupported,
                "Undefined zero exponentiation",
            ));
        };
        return Ok(Action::Return(vec![vm.num(result)?]));
    }
    let complex = ns.iter().any(|n| matches!(n, Number::Complex(_)))
        || name == "log"
            && ns
                .iter()
                .any(|n| n.compare(&Number::integer(0)) == Some(core::cmp::Ordering::Less))
        || matches!(name, "sqrt" | "log" | "expt")
            && ns[0].compare(&Number::integer(0)) == Some(core::cmp::Ordering::Less)
        || matches!(name, "asin" | "acos") && ns[0].as_f64().abs() > 1.0;
    let exact_power = name == "expt" && ns[0].is_exact() && ns[1].as_integer().is_ok();
    if name == "expt" && !exact_power {
        return Ok(Action::Return(vec![
            vm.num(crate::complex::power(&ns[0], &ns[1])?)?,
        ]));
    }
    if complex && !exact_power {
        return Ok(Action::Return(vec![
            vm.num(crate::complex::transcendental(name, &ns)?)?,
        ]));
    }
    if matches!(name, "finite?" | "infinite?" | "nan?") {
        let b = match name {
            "finite?" => matches!(ns[0], Number::Exact(_)) || ns[0].as_f64().is_finite(),
            "infinite?" => matches!(ns[0],Number::Inexact(n) if n.is_infinite()),
            _ => matches!(ns[0],Number::Inexact(n) if n.is_nan()),
        };
        return Ok(Action::Return(vec![Value::Boolean(b)]));
    }
    let value = match name {
        "floor" | "ceiling" | "truncate" | "round" => match &ns[0] {
            Number::Exact(n) => Number::Exact(BigRational::from_integer(rounded(n, name))),
            Number::Inexact(n) => Number::Inexact(match name {
                "floor" => libm::floor(*n),
                "ceiling" => libm::ceil(*n),
                "truncate" => libm::trunc(*n),
                _ => libm::rint(*n),
            }),
            Number::Complex(_) => unreachable!(),
        },
        "rationalize" => rationalize(&ns[0], &ns[1])?,
        "gcd" | "lcm" => {
            let mut selected = if name == "gcd" {
                BigInt::zero()
            } else {
                BigInt::one()
            };
            let mut approx = false;
            for n in &ns {
                approx |= matches!(n, Number::Inexact(_));
                let n = exact(n)?;
                if !n.is_integer() {
                    return Err(Error::new(ErrorKind::Type, "Expected integer"));
                }
                let n = n.to_integer();
                let g = gcd(selected.clone(), n.clone());
                selected = if name == "gcd" || g.is_zero() {
                    g
                } else {
                    ((selected / g) * n).abs()
                };
            }
            inexact(BigRational::from_integer(selected), approx)
        }
        "div" | "mod" | "div0" | "mod0" | "div-and-mod" | "div0-and-mod0" => {
            if matches!(ns[0],Number::Inexact(n) if !n.is_finite()) {
                return Err(assertion("Integer division requires a finite dividend"));
            }
            if ns[1].is_zero() {
                return Err(assertion("Integer division requires a nonzero divisor"));
            }
            let (q, r) = if matches!(ns[1],Number::Inexact(n) if !n.is_finite()) {
                (Number::Inexact(f64::NAN), Number::Inexact(f64::NAN))
            } else {
                let x = exact(&ns[0])?;
                let y = exact(&ns[1])?;
                let mut q = rounded(
                    &(&x / &y),
                    if y.is_negative() { "ceiling" } else { "floor" },
                );
                let mut r = x - &y * BigRational::from_integer(q.clone());
                if name.contains('0') && (&r * BigRational::from_integer(2.into())) >= y.abs() {
                    r -= y.abs();
                    q += y.numer().signum();
                }
                let approx = ns.iter().any(|n| matches!(n, Number::Inexact(_)));
                (
                    inexact(BigRational::from_integer(q), approx),
                    inexact(r, approx),
                )
            };
            if name.contains("and") {
                return Ok(Action::Return(vec![vm.num(q)?, vm.num(r)?]));
            }
            if name.starts_with("div") { q } else { r }
        }
        "expt" => {
            if let (true, Ok(power)) = (ns[0].is_exact(), ns[1].as_integer()) {
                let mut exponent = power
                    .abs()
                    .to_u32()
                    .filter(|n| *n <= 65536)
                    .ok_or_else(|| Error::new(ErrorKind::Resource, "Exponent limit exceeded"))?;
                let mut result = Number::one();
                let mut factor = ns[0].clone();
                while exponent > 0 {
                    if exponent & 1 != 0 {
                        result = result.calculate(&factor, '*', vm.limits.number_bits)?;
                    }
                    exponent >>= 1;
                    if exponent > 0 {
                        factor = factor.calculate(&factor, '*', vm.limits.number_bits)?;
                    }
                }
                if power.is_negative() {
                    Number::one().calculate(&result, '/', vm.limits.number_bits)?
                } else {
                    result
                }
            } else {
                Number::Inexact(libm::pow(ns[0].as_f64(), ns[1].as_f64()))
            }
        }
        "sqrt" => {
            if let Number::Exact(n) = &ns[0] {
                if n.is_negative() {
                    return Err(Error::new(
                        ErrorKind::Unsupported,
                        "Complex square root pending",
                    ));
                }
                let a = n.numer().sqrt();
                let b = n.denom().sqrt();
                if &a * &a == *n.numer() && &b * &b == *n.denom() {
                    Number::Exact(BigRational::new(a, b))
                } else {
                    let shift = (n.numer().bits() as i64 - n.denom().bits() as i64) & !1;
                    Number::Inexact(libm::scalbn(
                        libm::sqrt(Number::Exact(scale(n, -shift)).as_f64()),
                        (shift / 2) as i32,
                    ))
                }
            } else {
                Number::Inexact(libm::sqrt(ns[0].as_f64()))
            }
        }
        "log" => Number::Inexact(if ns.len() == 2 {
            log_positive(&ns[0]) / log_positive(&ns[1])
        } else {
            log_positive(&ns[0])
        }),
        "atan" => Number::Inexact(if ns.len() == 2 {
            atan2(&ns[0], &ns[1])
        } else {
            libm::atan(ns[0].as_f64())
        }),
        _ => {
            let n = ns[0].as_f64();
            Number::Inexact(match name {
                "exp" => libm::exp(n),
                "sin" => libm::sin(n),
                "cos" => libm::cos(n),
                "tan" => libm::tan(n),
                "asin" => libm::asin(n),
                "acos" => libm::acos(n),
                _ => {
                    return Err(Error::new(
                        ErrorKind::Unsupported,
                        "Unknown numeric operation",
                    ));
                }
            })
        }
    };
    Ok(Action::Return(vec![vm.num(value)?]))
}
