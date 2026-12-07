use crate::{Number, Result, Vm, numeric::scale, reduced_angle::ReducedAngle};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

fn exact(x: f64) -> BigRational {
    BigRational::from_float(x).expect("finite coefficient")
}

fn rounded(q: &BigRational) -> f64 {
    q.to_f64().unwrap_or_else(|| {
        if q.is_negative() {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        }
    })
}

fn coefficient(phase: &ReducedAngle, cosine: bool) -> BigRational {
    match phase.tiny_component(cosine) {
        Some((q, true)) => -q,
        Some((q, false)) => q.clone(),
        None => exact(phase.component(cosine)),
    }
}

// Reserve each exact temporary using the JVM integer workspace formula.
fn charge(vm: &Vm, a: &BigRational, b: &BigRational) -> Result<()> {
    let bits = [a.numer(), a.denom(), b.numer(), b.denom()]
        .into_iter()
        .map(|n| {
            let bits = n.bits();
            bits - u64::from(n.is_negative() && n.trailing_zeros() == Some(bits - 1))
        })
        .max()
        .unwrap_or(0);
    crate::runtime_costs::integer_bits(bits, vm.heap.budget.as_ref(), Some(&vm.cancellation))
}

fn product(vm: &Vm, a: &BigRational, b: &BigRational) -> Result<BigRational> {
    charge(vm, a, b)?;
    Ok(a * b)
}

fn divide(vm: &Vm, a: &BigRational, b: &BigRational) -> Result<BigRational> {
    charge(vm, a, b)?;
    Ok(a / b)
}

fn negate(vm: &Vm, value: &BigRational) -> Result<BigRational> {
    charge(vm, &BigRational::zero(), value)?;
    Ok(-value)
}

fn exp_times(vm: &Vm, growth: &BigRational, factor: &BigRational, shift: i64) -> Result<f64> {
    if factor.is_zero() {
        return Ok(0.0);
    }
    let x = rounded(growth);
    let exponent = factor.numer().bits() as i64 - factor.denom().bits() as i64 + shift;
    let estimate = x + exponent as f64 * core::f64::consts::LN_2;
    let sign = if factor.is_negative() { -1.0 } else { 1.0 };
    if estimate > 800.0 {
        return Ok(f64::INFINITY.copysign(sign));
    }
    if estimate < -800.0 {
        return Ok(0.0_f64.copysign(sign));
    }
    let k = libm::rint(x / core::f64::consts::LN_2) as i64;
    // floor(log(2)*2^128)/2^128 retains the residual when exp(x) alone would overflow.
    let ln2 = BigRational::new(
        BigInt::from(0xb17217f7d1cf79abc9e3b39803f2f6af_u128),
        BigInt::one() << 128,
    );
    let integral = product(vm, &BigRational::from_integer(k.into()), &ln2)?;
    charge(vm, growth, &integral)?;
    let residual = rounded(&(growth - integral));
    Ok(rounded(&product(
        vm,
        &exact(libm::exp(residual)),
        &scale(factor, k + shift),
    )?))
}

fn sinh_small(y: &BigRational) -> BigRational {
    let t = rounded(y);
    if t.abs() < 1.0 / ((1u32 << 30) as f64) {
        y.clone()
    } else {
        exact(libm::sinh(t))
    }
}

fn cosh_unit(t: f64) -> f64 {
    debug_assert!((0.0..=1.0).contains(&t));
    // StrictMath switches from the expm1 identity at half log(2).
    if t.to_bits() >> 32 < 0x3fd6_2e43 {
        let delta = libm::expm1(t);
        let u = 1.0 + delta;
        1.0 + delta * delta / (u + u)
    } else {
        let u = libm::exp(t);
        0.5 * u + 0.5 / u
    }
}

fn tangent(
    vm: &Vm,
    sin: &BigRational,
    cos: &BigRational,
    y: &BigRational,
    abs_y: &BigRational,
) -> Result<(f64, f64)> {
    let t = rounded(abs_y);
    let sc = product(vm, sin, cos)?;
    if t > 1.0 {
        let decay = scale(&negate(vm, abs_y)?, 1);
        let q = libm::exp(-2.0 * t);
        let c = rounded(cos);
        let denominator = (1.0 - q) * (1.0 - q) + 4.0 * q * c * c;
        let factor = divide(vm, &sc, &exact(denominator))?;
        let im = (1.0 - q * q) / denominator;
        return Ok((
            exp_times(vm, &decay, &factor, 2)?,
            if y.is_negative() { -im } else { im },
        ));
    }
    let sh = sinh_small(y);
    let c2 = product(vm, cos, cos)?;
    let sh2 = product(vm, &sh, &sh)?;
    charge(vm, &c2, &sh2)?;
    let denominator = c2 + sh2;
    let im = product(vm, &sh, &exact(cosh_unit(t)))?;
    Ok((
        rounded(&divide(vm, &sc, &denominator)?),
        rounded(&divide(vm, &im, &denominator)?),
    ))
}

pub(crate) fn evaluate(vm: &Vm, op: &str, real: &Number, imaginary: &Number) -> Result<Number> {
    let (Number::Exact(x), Number::Exact(y)) = (real, imaginary) else {
        unreachable!()
    };
    let exp = op == "exp";
    let phase = ReducedAngle::new(
        if exp { imaginary } else { real },
        vm.heap.budget.as_ref(),
        Some(&vm.cancellation),
    )?;
    let sin = coefficient(&phase, false);
    let cos = coefficient(&phase, true);
    let (re, im) = if exp {
        (exp_times(vm, x, &cos, 0)?, exp_times(vm, x, &sin, 0)?)
    } else {
        let positive;
        let abs_y = if y.is_negative() {
            positive = negate(vm, y)?;
            &positive
        } else {
            y
        };
        if op == "tan" {
            tangent(vm, &sin, &cos, y, abs_y)?
        } else {
            let cosine = op == "cos";
            let (a, b) = if cosine { (&cos, &sin) } else { (&sin, &cos) };
            let t = rounded(abs_y);
            let (re, im) = if t <= 1.0 {
                (
                    rounded(&product(vm, &exact(cosh_unit(t)), a)?),
                    rounded(&product(vm, &sinh_small(abs_y), b)?),
                )
            } else {
                let correction = libm::exp(-2.0 * t);
                (
                    exp_times(vm, abs_y, &product(vm, a, &exact(1.0 + correction))?, -1)?,
                    exp_times(vm, abs_y, &product(vm, b, &exact(1.0 - correction))?, -1)?,
                )
            };
            (re, if y.is_negative() != cosine { -im } else { im })
        }
    };
    Number::rectangular(Number::Inexact(re), Number::Inexact(im))
}
