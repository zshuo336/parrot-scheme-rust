use crate::checked_magnitude::{allocation, product, sum};
use crate::{Cancellation, Error, ErrorKind, Number, Result, resources::ResourceBudget};
use num_bigint::{BigInt, MagnitudeDivision, Sign};
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

// Big-endian floor((pi/2) * 2^133120), including the integer byte.
const HALF_PI: &[u8; 16641] = include_bytes!("half-pi.bin");
const BITS: u64 = (HALF_PI.len() as u64 - 1) * 8;

pub(crate) struct ReducedAngle {
    radians: f64,
    quadrant: u8,
    tiny: Option<BigRational>,
}

impl ReducedAngle {
    pub(crate) fn new(
        angle: &Number,
        budget: Option<&ResourceBudget>,
        cancel: Option<&Cancellation>,
    ) -> Result<Self> {
        let radians = angle.real()?.as_f64();
        let mut direct = Self {
            radians,
            quadrant: 0,
            tiny: None,
        };
        let Number::Exact(exact) = angle else {
            return Ok(direct);
        };
        let n = exact.numer();
        let d = exact.denom();
        if radians.abs() <= 0.5 || (d.is_one() && n.bits() <= 53) {
            if radians.abs() < f64::MIN_POSITIVE {
                let Number::Exact(tiny) = angle.try_copy()? else {
                    unreachable!()
                };
                direct.tiny = Some(tiny);
            }
            return Ok(direct);
        }
        let mut bits = n
            .bits()
            .saturating_add(96)
            .saturating_sub(d.bits())
            .max(128);
        while bits <= BITS {
            // BigInteger.bitLength excludes the sign bit for negative powers of two.
            let n_width =
                n.bits() - u64::from(n.is_negative() && n.trailing_zeros() == Some(n.bits() - 1));
            crate::runtime_costs::integer_bits(n_width.max(d.bits()) + bits + 2, budget, cancel)?;
            let octets = bits.div_ceil(8) as usize;
            let (_, prefix) =
                crate::integer_input::binary_field(&HALF_PI[..=octets], false, false)?.into_parts();
            let prefix = prefix
                .try_shift_magnitude(bits as i64 - (octets * 8) as i64)
                .map_err(allocation)?;
            let unit = product(d.magnitude(), &prefix, cancel)?;
            let scaled = n
                .magnitude()
                .try_shift_magnitude(bits as i64)
                .map_err(allocation)?;
            let mut division = MagnitudeDivision::new(scaled, &unit).map_err(allocation)?;
            let (mut quotient, mut upper) = loop {
                if let core::task::Poll::Ready(parts) = division.advance() {
                    break parts;
                }
                if let Some(token) = cancel {
                    token.check()?;
                }
            };
            let upper_negative = upper.try_shift_magnitude(1).map_err(allocation)? > unit;
            if upper_negative {
                quotient = quotient.try_mul_add_u32(1, 1).map_err(allocation)?;
                upper = unit - &upper;
            }
            // The true scaled remainder lies between signed_upper-error and signed_upper.
            let error = product(&quotient, d.magnitude(), cancel)?;
            if error.is_zero() || upper.bits() > error.bits() + 72 {
                let twice = upper.try_shift_magnitude(1).map_err(allocation)?;
                let (negative, magnitude) = if upper_negative {
                    (true, sum(&twice, &error)?)
                } else if twice < error {
                    (true, error - &twice)
                } else {
                    (false, twice - &error)
                };
                let sign = if negative ^ n.is_negative() {
                    Sign::Minus
                } else {
                    Sign::Plus
                };
                let denominator = d
                    .magnitude()
                    .try_shift_magnitude(bits as i64 + 1)
                    .map_err(allocation)?;
                let remainder = BigRational::new_raw(
                    BigInt::from_biguint(sign, magnitude),
                    BigInt::from(denominator),
                );
                let radians = crate::binary_float::binary64(&remainder);
                let q = u8::from(quotient.bit(0)) | (u8::from(quotient.bit(1)) << 1);
                let tiny = if radians.abs() < f64::MIN_POSITIVE {
                    let (numerator, denominator) = remainder.into_raw();
                    Some(crate::number::reduced_literal(numerator, denominator)?)
                } else {
                    None
                };
                return Ok(Self {
                    radians,
                    quadrant: if n.is_negative() { (4 - q) & 3 } else { q },
                    tiny,
                });
            }
            if bits == BITS {
                break;
            }
            bits = (2 * bits).min(BITS);
        }
        Err(Error::new(
            ErrorKind::Restriction,
            "Exact angle reduction precision exceeded",
        ))
    }

    pub(crate) fn component(&self, cosine: bool) -> f64 {
        let direction = (self.quadrant + u8::from(cosine)) & 3;
        let value = if direction & 1 == 0 {
            crate::strict_math::sin(self.radians)
        } else {
            crate::strict_math::cos(self.radians)
        };
        if direction >= 2 { -value } else { value }
    }

    pub(crate) fn tiny_component(&self, cosine: bool) -> Option<(&BigRational, bool)> {
        let direction = (self.quadrant + u8::from(cosine)) & 3;
        self.tiny
            .as_ref()
            .filter(|_| direction & 1 == 0)
            .map(|r| (r, direction == 2))
    }

    pub(crate) fn tangent(&self) -> f64 {
        let value = libm::tan(self.radians);
        if self.quadrant & 1 == 0 {
            value
        } else {
            -1.0 / value
        }
    }
}
