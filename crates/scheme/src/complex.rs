use crate::{Error, ErrorKind, Number, Result, heap::Value, primitives::Action, vm::Vm};
use alloc::{vec, vec::Vec};
use core::cmp::Ordering;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

pub(crate) const NAMES: &[&str] = &[
    "make-rectangular",
    "make-polar",
    "real-part",
    "imag-part",
    "magnitude",
    "angle",
    "real-valued?",
    "rational-valued?",
    "integer-valued?",
];
#[derive(Clone, Copy)]
struct Approx {
    re: f64,
    im: f64,
}
impl Approx {
    fn from(n: &Number) -> Self {
        let (re, im) = n.parts();
        Self {
            re: re.as_f64(),
            im: im.as_f64(),
        }
    }
    fn number(self) -> Result<Number> {
        Number::rectangular(Number::Inexact(self.re), Number::Inexact(self.im))
    }
    fn add(self, b: Self) -> Self {
        Self {
            re: self.re + b.re,
            im: self.im + b.im,
        }
    }
    fn neg(self) -> Self {
        Self {
            re: -self.re,
            im: -self.im,
        }
    }
    fn mul(self, b: Self) -> Self {
        Self {
            re: self.re * b.re - self.im * b.im,
            im: self.re * b.im + self.im * b.re,
        }
    }
    fn div(self, b: Self) -> Self {
        let scale = b.re.abs().max(b.im.abs());
        if scale.is_finite() && scale > 0.0 {
            let c = b.re / scale;
            let d = b.im / scale;
            let denominator = c * c + d * d;
            Self {
                re: ((self.re / scale) * c + (self.im / scale) * d) / denominator,
                im: ((self.im / scale) * c - (self.re / scale) * d) / denominator,
            }
        } else {
            let denominator = b.re * b.re + b.im * b.im;
            Self {
                re: (self.re * b.re + self.im * b.im) / denominator,
                im: (self.im * b.re - self.re * b.im) / denominator,
            }
        }
    }
    fn exp(self) -> Self {
        let r = libm::exp(self.re);
        Self {
            re: r * libm::cos(self.im),
            im: r * libm::sin(self.im),
        }
    }
    fn log(self) -> Self {
        Self {
            re: libm::log(libm::hypot(self.re, self.im)),
            im: libm::atan2(self.im, self.re),
        }
    }
    fn sqrt(self) -> Self {
        if self.im.is_infinite() {
            return Self {
                re: f64::INFINITY,
                im: self.im,
            };
        }
        if self.re == f64::INFINITY {
            return Self {
                re: self.re,
                im: libm::copysign(0.0, self.im),
            };
        }
        if self.re == f64::NEG_INFINITY {
            return Self {
                re: 0.0,
                im: libm::copysign(f64::INFINITY, self.im),
            };
        }
        let scale = self.re.abs().max(self.im.abs());
        if scale == 0.0 {
            return Self {
                re: 0.0,
                im: self.im,
            };
        }
        let x = self.re / scale;
        let y = self.im / scale;
        let large = libm::sqrt(scale) * libm::sqrt((libm::hypot(x, y) + x.abs()) / 2.0);
        let small = (self.im.abs() / large) / 2.0;
        if self.re >= 0.0 {
            Self {
                re: large,
                im: libm::copysign(small, self.im),
            }
        } else {
            Self {
                re: small,
                im: libm::copysign(large, self.im),
            }
        }
    }
    fn sin(self) -> Self {
        Self {
            re: libm::sin(self.re) * libm::cosh(self.im),
            im: libm::cos(self.re) * libm::sinh(self.im),
        }
    }
    fn cos(self) -> Self {
        Self {
            re: libm::cos(self.re) * libm::cosh(self.im),
            im: -libm::sin(self.re) * libm::sinh(self.im),
        }
    }
    fn asin(self) -> Self {
        let iz = Self {
            re: -self.im,
            im: self.re,
        };
        let root = Self { re: 1.0, im: 0.0 }.add(self.mul(self).neg()).sqrt();
        let log = iz.add(root).log();
        Self {
            re: log.im,
            im: -log.re,
        }
    }
    fn acos(self) -> Self {
        let a = self.asin();
        Self {
            re: core::f64::consts::FRAC_PI_2 - a.re,
            im: -a.im,
        }
    }
    fn atan(self) -> Self {
        let iz = Self {
            re: -self.im,
            im: self.re,
        };
        let a = Self { re: 1.0, im: 0.0 }.add(iz.neg()).log();
        let b = Self { re: 1.0, im: 0.0 }.add(iz).log();
        Self {
            re: (b.im - a.im) / 2.0,
            im: (a.re - b.re) / 2.0,
        }
    }
}
pub(crate) fn polar(radius: Number, angle: Number) -> Result<Number> {
    radius.real()?;
    angle.real()?;
    if angle.is_exact() && angle.is_zero() {
        return Ok(radius);
    }
    let (r, t) = (radius.as_f64(), angle.as_f64());
    Approx {
        re: r * libm::cos(t),
        im: r * libm::sin(t),
    }
    .number()
}
pub(crate) fn calculate(x: &Number, y: &Number, op: char, bits: u64) -> Result<Number> {
    let (a, b) = x.parts();
    let (c, d) = y.parts();
    if matches!(op, '*' | '/') && (!x.is_exact() || !y.is_exact()) {
        let (x, y) = (Approx::from(x), Approx::from(y));
        return if op == '*' { x.mul(y) } else { x.div(y) }.number();
    }
    let calc = |a: &Number, b: &Number, op| a.calculate(b, op, u64::MAX);
    let value = match op {
        '+' | '-' => Number::rectangular(calc(&a, &c, op)?, calc(&b, &d, op)?)?,
        '*' => Number::rectangular(
            calc(&calc(&a, &c, '*')?, &calc(&b, &d, '*')?, '-')?,
            calc(&calc(&a, &d, '*')?, &calc(&b, &c, '*')?, '+')?,
        )?,
        '/' => {
            let norm = calc(&calc(&c, &c, '*')?, &calc(&d, &d, '*')?, '+')?;
            Number::rectangular(
                calc(
                    &calc(&calc(&a, &c, '*')?, &calc(&b, &d, '*')?, '+')?,
                    &norm,
                    '/',
                )?,
                calc(
                    &calc(&calc(&b, &c, '*')?, &calc(&a, &d, '*')?, '-')?,
                    &norm,
                    '/',
                )?,
            )?
        }
        _ => {
            return Err(Error::new(
                ErrorKind::State,
                "Invalid complex arithmetic operation",
            ));
        }
    };
    value.bounded(bits)
}
pub(crate) fn sqrt_real(n: &Number) -> Result<Number> {
    if let Number::Exact(n) = n {
        if n.is_negative() {
            return Number::rectangular(Number::integer(0), sqrt_real(&Number::Exact(-n))?);
        }
        let a = n.numer().sqrt();
        let b = n.denom().sqrt();
        if &a * &a == *n.numer() && &b * &b == *n.denom() {
            Ok(Number::Exact(BigRational::new(a, b)))
        } else {
            let shift = (n.numer().bits() as i64 - n.denom().bits() as i64) & !1;
            Ok(Number::Inexact(libm::scalbn(
                libm::sqrt(Number::Exact(crate::numeric::scale(n, -shift)).as_f64()),
                (shift / 2) as i32,
            )))
        }
    } else {
        Ok(Number::Inexact(libm::sqrt(n.as_f64())))
    }
}
fn norm(n: &Number) -> Result<Number> {
    let (a, b) = n.parts();
    a.calculate(&a, '*', u64::MAX)?
        .calculate(&b.calculate(&b, '*', u64::MAX)?, '+', u64::MAX)
}
fn angle(n: &Number) -> f64 {
    let (re, im) = n.parts();
    crate::numeric::atan2(&im, &re)
}
fn approximation_product(approximation: f64, exact: &BigRational) -> f64 {
    Number::Exact(BigRational::from_float(approximation).expect("finite approximation") * exact)
        .as_f64()
}
fn log_product(positive: &BigRational, multiplier: &BigRational) -> f64 {
    if positive.numer() << 1usize >= *positive.denom()
        && *positive.numer() <= positive.denom() << 1usize
    {
        let offset = positive - BigRational::one();
        let x = Number::Exact(offset.clone()).as_f64();
        approximation_product(
            if x == 0.0 { 1.0 } else { libm::log1p(x) / x },
            &(offset * multiplier),
        )
    } else {
        approximation_product(
            crate::numeric::log_positive(&Number::Exact(positive.clone())),
            multiplier,
        )
    }
}
fn angle_product(y: &Number, x: &Number, multiplier: &BigRational) -> Result<f64> {
    let (a, b) = (crate::numeric::exact(y)?, crate::numeric::exact(x)?);
    if b.is_positive() && a.abs() <= b {
        let ratio = a / b;
        let t = Number::Exact(ratio.clone()).as_f64();
        Ok(approximation_product(
            if t == 0.0 { 1.0 } else { libm::atan(t) / t },
            &(ratio * multiplier),
        ))
    } else {
        Ok(approximation_product(
            crate::numeric::atan2(y, x),
            multiplier,
        ))
    }
}
fn pi_multiple(turn: &BigRational) -> BigRational {
    let period = turn.denom() << 1usize;
    let mut n = turn.numer() % &period;
    if n.is_negative() {
        n += period;
    }
    BigRational::new(n, turn.denom().clone())
}
fn phase_component(log_magnitude: f64, factor: f64, log_factor: f64) -> f64 {
    let magnitude = libm::exp(log_magnitude);
    if magnitude.is_finite() && magnitude >= f64::MIN_POSITIVE && factor.abs() >= f64::MIN_POSITIVE
    {
        magnitude * factor
    } else {
        libm::copysign(libm::exp(log_magnitude + log_factor), factor)
    }
}
fn pi_phase_power(log_magnitude: f64, turn: &BigRational) -> Result<Number> {
    let turn = pi_multiple(turn);
    let (n, d) = (turn.numer(), turn.denom());
    let quadrant = (((n << 2usize) + d) / (d << 1usize))
        .to_u32()
        .expect("reduced quadrant");
    let residual = BigRational::new((n << 1usize) - d * quadrant, d << 1usize);
    if residual.is_zero() {
        let magnitude = libm::exp(log_magnitude);
        return match quadrant & 3 {
            0 => Ok(Number::Inexact(magnitude)),
            1 => Approx {
                re: 0.0,
                im: magnitude,
            }
            .number(),
            2 => Ok(Number::Inexact(-magnitude)),
            _ => Approx {
                re: 0.0,
                im: -magnitude,
            }
            .number(),
        };
    }
    let distance = Number::Exact(residual.abs());
    let theta = core::f64::consts::PI * distance.as_f64();
    let (sin, cos) = (libm::sin(theta), libm::cos(theta));
    let log_sin = crate::numeric::log_positive(&distance)
        + libm::log(core::f64::consts::PI)
        + if theta == 0.0 {
            0.0
        } else {
            libm::log(sin / theta)
        };
    let cosine = phase_component(log_magnitude, cos, libm::log(cos));
    let sine = libm::copysign(
        phase_component(log_magnitude, sin, log_sin),
        if residual.is_negative() { -1.0 } else { 1.0 },
    );
    match quadrant & 3 {
        0 => Approx {
            re: cosine,
            im: sine,
        },
        1 => Approx {
            re: -sine,
            im: cosine,
        },
        2 => Approx {
            re: -cosine,
            im: -sine,
        },
        _ => Approx {
            re: sine,
            im: -cosine,
        },
    }
    .number()
}
pub(crate) fn power(base: &Number, exponent: &Number) -> Result<Number> {
    if base.real().is_ok() && exponent.real().is_ok() {
        let (a, b) = (base.as_f64(), exponent.as_f64());
        if !base.is_exact()
            || a.is_finite()
                && crate::numeric::exact(base)? == BigRational::from_float(a).unwrap()
                && matches!(exponent, Number::Inexact(_))
        {
            let result = libm::pow(a, b);
            if !(a < 0.0 && b.is_finite() && b % 1.0 != 0.0) {
                return Ok(Number::Inexact(result));
            }
        }
    }
    let (p, q) = exponent.parts();
    if base.is_exact()
        && [&p, &q]
            .iter()
            .all(|n| n.is_exact() || n.as_f64().is_finite())
    {
        let (p, q) = (crate::numeric::exact(&p)?, crate::numeric::exact(&q)?);
        let (a, b) = base.parts();
        if a.is_zero() || b.is_zero() {
            let axis = if b.is_zero() { &a } else { &b };
            let magnitude = crate::numeric::exact(axis)?.abs();
            let phase = if b.is_zero() {
                if a.compare(&Number::integer(0)) == Some(Ordering::Less) {
                    BigRational::one()
                } else {
                    BigRational::zero()
                }
            } else {
                BigRational::new(
                    if b.compare(&Number::integer(0)) == Some(Ordering::Less) {
                        (-1).into()
                    } else {
                        1.into()
                    },
                    2.into(),
                )
            };
            let real = log_product(&magnitude, &p)
                - approximation_product(core::f64::consts::PI, &(&phase * &q));
            let turn = &phase * &p;
            if q.is_zero() || magnitude.is_one() {
                return pi_phase_power(real, &turn);
            }
            return Approx {
                re: real,
                im: log_product(&magnitude, &q)
                    + core::f64::consts::PI * Number::Exact(pi_multiple(&turn)).as_f64(),
            }
            .exp()
            .number();
        }
        let norm = crate::numeric::exact(&norm(base)?)?;
        let half_p = crate::numeric::scale(&p, -1);
        let half_q = crate::numeric::scale(&q, -1);
        return Approx {
            re: log_product(&norm, &half_p) - angle_product(&b, &a, &q)?,
            im: log_product(&norm, &half_q) + angle_product(&b, &a, &p)?,
        }
        .exp()
        .number();
    }
    logarithm(base)?.mul(Approx::from(exponent)).exp().number()
}
fn logarithm(n: &Number) -> Result<Approx> {
    if n.is_exact() && !n.is_zero() {
        let re = if matches!(n, Number::Complex(_)) {
            crate::numeric::log_positive(&norm(n)?) / 2.0
        } else {
            crate::numeric::log_positive(&if n.compare(&Number::integer(0)) == Some(Ordering::Less)
            {
                n.negated()
            } else {
                n.clone()
            })
        };
        Ok(Approx { re, im: angle(n) })
    } else {
        Ok(Approx::from(n).log())
    }
}
pub(crate) fn transcendental(name: &str, ns: &[Number]) -> Result<Number> {
    let n = &ns[0];
    let z = Approx::from(n);
    if name == "sqrt" && n.is_exact() {
        if !matches!(n, Number::Complex(_)) {
            return sqrt_real(n);
        }
        let (a, b) = n.parts();
        if b.is_zero() && a.compare(&Number::integer(0)) == Some(Ordering::Less) {
            return Number::rectangular(Number::integer(0), sqrt_real(&a.negated())?);
        }
        if let (Number::Exact(a), Number::Exact(b)) = (&a, &b) {
            let shift = [a, b]
                .iter()
                .filter(|n| !n.is_zero())
                .map(|n| n.numer().bits() as i64 - n.denom().bits() as i64)
                .max()
                .unwrap_or(0)
                & !1;
            let scaled = Approx {
                re: Number::Exact(crate::numeric::scale(a, -shift)).as_f64(),
                im: Number::Exact(crate::numeric::scale(b, -shift)).as_f64(),
            }
            .sqrt();
            let positive = !a.is_negative();
            let main = if positive { scaled.re } else { scaled.im.abs() };
            let denominator = crate::numeric::scale(
                &BigRational::from_float(2.0 * main)
                    .ok_or_else(|| Error::new(ErrorKind::Numeric, "Invalid complex root"))?,
                shift / 2,
            );
            let minor = Number::Exact(b.abs() / denominator).as_f64();
            let large = libm::scalbn(main, (shift / 2) as i32);
            return Approx {
                re: if positive { large } else { minor },
                im: libm::copysign(
                    if positive { minor } else { large },
                    if b.is_negative() { -1.0 } else { 1.0 },
                ),
            }
            .number();
        }
    }
    let value = match name {
        "exp" => z.exp(),
        "log" => {
            let value = logarithm(n)?;
            if ns.len() == 2 {
                value.div(logarithm(&ns[1])?)
            } else {
                value
            }
        }
        "sin" => z.sin(),
        "cos" => z.cos(),
        "tan" => z.sin().div(z.cos()),
        "asin" => z.asin(),
        "acos" => z.acos(),
        "atan" => z.atan(),
        "sqrt" => z.sqrt(),
        "expt" => {
            let log = logarithm(n)?;
            let exponent = Approx::from(&ns[1]);
            if n.is_exact()
                && n.real().is_ok()
                && n.compare(&Number::integer(0)) == Some(Ordering::Less)
                && ns[1].real().is_ok()
            {
                if let Number::Exact(p) = &ns[1] {
                    let twice = p * BigRational::from_integer(2.into());
                    if twice.is_integer() {
                        let turns = twice.to_integer();
                        let q = ((&turns % 4u32) + 4u32).to_u32().unwrap() % 4;
                        let r = libm::exp(log.re * exponent.re);
                        return if q % 2 == 0 {
                            Ok(Number::Inexact(if q == 0 { r } else { -r }))
                        } else {
                            Approx {
                                re: 0.0,
                                im: if q == 1 { r } else { -r },
                            }
                            .number()
                        };
                    }
                }
            }
            log.mul(exponent).exp()
        }
        _ => {
            return Err(Error::new(
                ErrorKind::Unsupported,
                "Unknown complex function",
            ));
        }
    };
    value.number()
}
pub(crate) fn call(vm: &mut Vm, name: &str, args: Vec<Value>) -> Result<Action> {
    let count = if matches!(name, "make-rectangular" | "make-polar") {
        2
    } else {
        1
    };
    if args.len() != count {
        return Err(Error::new(
            ErrorKind::Arity,
            "Complex operation argument count mismatch",
        ));
    }
    if matches!(
        name,
        "real-valued?" | "rational-valued?" | "integer-valued?"
    ) {
        let yes = vm.number(&args[0]).is_ok_and(|n| {
            let (a, b) = n.parts();
            b.is_zero()
                && match name {
                    "real-valued?" => true,
                    "rational-valued?" => a.is_exact() || a.as_f64().is_finite(),
                    _ => {
                        a.as_integer().is_ok() || a.as_f64().is_finite() && a.as_f64() % 1.0 == 0.0
                    }
                }
        });
        return Ok(Action::Return(vec![Value::Boolean(yes)]));
    }
    let ns = args
        .iter()
        .map(|v| vm.number(v))
        .collect::<Result<Vec<_>>>()?;
    let n = match name {
        "make-rectangular" => Number::rectangular(ns[0].clone(), ns[1].clone())?,
        "make-polar" => polar(ns[0].clone(), ns[1].clone())?,
        "real-part" => ns[0].parts().0,
        "imag-part" => ns[0].parts().1,
        "magnitude" => {
            if ns[0].is_exact() {
                sqrt_real(&norm(&ns[0])?)?
            } else {
                let z = Approx::from(&ns[0]);
                Number::Inexact(libm::hypot(z.re, z.im))
            }
        }
        "angle" => Number::Inexact(angle(&ns[0])),
        _ => return Err(Error::new(ErrorKind::State, "Unknown complex operation")),
    };
    Ok(Action::Return(vec![vm.num(n)?]))
}
