//! Bounds on pi/2 from consecutive sums of the alternating Chudnovsky series.
use crate::checked_magnitude::{allocation, product, sum};
use crate::{Cancellation, Error, ErrorKind, Result, resources::ResourceBudget};
use core::task::Poll;
use num_bigint::{BigUint, MagnitudeDivision};

pub(super) struct Precision<'a> {
    pub budget: Option<&'a ResourceBudget>,
    pub cancel: Option<&'a Cancellation>,
}

pub(super) fn checked_bits(bits: u64) -> Result<u64> {
    if bits > (i32::MAX as u64 - 16) / 2 {
        return Err(Error::try_message(
            ErrorKind::Restriction,
            "Exact angle exceeds integer index range",
        ));
    }
    Ok(bits)
}

pub(super) fn shift(n: &BigUint, bits: i64) -> Result<BigUint> {
    n.try_shift_magnitude(bits).map_err(allocation)
}

fn increment(n: &BigUint) -> Result<BigUint> {
    sum(n, &BigUint::ONE)
}

impl Precision<'_> {
    fn poll(&self) -> Result<()> {
        if let Some(token) = self.cancel {
            token.check()?;
        }
        Ok(())
    }

    pub fn storage(&self, bits: u64) -> Result<()> {
        self.poll()?;
        if let Some(b) = self.budget {
            let words = 1 + bits / 32;
            b.work(4 * words)?;
            b.allocate(64 + 16 * words)?;
        }
        Ok(())
    }

    pub fn multiply(&self, a: &BigUint, b: &BigUint) -> Result<BigUint> {
        if let Some(ledger) = self.budget {
            ledger.work((a.bits() / 32 + 1).saturating_mul(b.bits() / 32 + 1))?;
        }
        self.storage(a.bits() + b.bits() + 2)?;
        product(a, b, self.cancel)
    }

    fn divide(&self, n: BigUint, d: &BigUint) -> Result<(BigUint, BigUint)> {
        self.poll()?;
        let mut division = MagnitudeDivision::new(n, d).map_err(allocation)?;
        loop {
            if let Poll::Ready(result) = division.advance() {
                return Ok(result);
            }
            self.poll()?;
        }
    }

    pub fn div_rem(&self, n: BigUint, d: &BigUint) -> Result<(BigUint, BigUint)> {
        if let Some(ledger) = self.budget {
            let quotient_bits = n.bits().saturating_sub(d.bits());
            ledger.work((quotient_bits / 32 + 1).saturating_mul(d.bits() / 32 + 1))?;
        }
        self.storage(n.bits() + d.bits())?;
        self.divide(n, d)
    }

    // Refine the smaller root first. Its successor, scaled back up, is an
    // upper bound; integer Newton steps decrease to the exact floor.
    fn scaled_root(&self, bits: u64) -> Result<BigUint> {
        self.poll()?;
        if bits == 0 {
            return Ok(BigUint::from(100u32));
        }
        let previous = bits / 2;
        let mut x = shift(
            &increment(&self.scaled_root(previous)?)?,
            (bits - previous) as i64,
        )?;
        let n = shift(&BigUint::from(10005u32), (2 * bits) as i64)?;
        loop {
            let (q, _) = self.divide(n.try_clone_magnitude().map_err(allocation)?, &x)?;
            if q >= x {
                return Ok(x);
            }
            x = shift(&sum(&x, &q)?, -1)?;
        }
    }

    fn partial_sum(&self, start: u64, end: u64) -> Result<Sum> {
        if end - start == 1 {
            return self.term(start);
        }
        let mid = start + (end - start) / 2;
        self.append(&self.partial_sum(start, mid)?, &self.partial_sum(mid, end)?)
    }

    fn term(&self, k: u64) -> Result<Sum> {
        self.poll()?;
        if let Some(b) = self.budget {
            b.allocate(512)?;
        }
        if k == 0 {
            return Ok(Sum {
                p: BigUint::ONE,
                q: BigUint::ONE,
                t: BigUint::from(13_591_409u32),
                negative: false,
            });
        }
        // checked_bits bounds k below 24 million, so all three exact factors fit u128.
        let i = u128::from(k);
        let p = (6 * i - 5) * (2 * i - 1) * (6 * i - 1);
        let q = i * i * i * 10_939_058_860_032_000;
        let t = p * (13_591_409 + 545_140_134 * i);
        Ok(Sum {
            p: from_u128(p)?,
            q: from_u128(q)?,
            t: from_u128(t)?,
            negative: k % 2 == 1,
        })
    }

    fn append(&self, a: &Sum, b: &Sum) -> Result<Sum> {
        let left = self.multiply(&a.t, &b.q)?;
        let right = self.multiply(&a.p, &b.t)?;
        let (negative, t) = if a.negative == b.negative {
            (a.negative, sum(&left, &right)?)
        } else if left >= right {
            (a.negative, left - right)
        } else {
            (b.negative, right - left)
        };
        Ok(Sum {
            p: self.multiply(&a.p, &b.p)?,
            q: self.multiply(&a.q, &b.q)?,
            t,
            negative,
        })
    }

    fn scaled_ratio(&self, root: &BigUint, partial: &Sum, guard: u64) -> Result<BigUint> {
        let factor = self.multiply(&BigUint::from(213_440u32), root)?;
        let n = self.multiply(&factor, &partial.q)?;
        let (q, _) = self.div_rem(n, &partial.t)?;
        shift(&q, -(guard as i64))
    }

    pub fn floor(&self, bits: u64) -> Result<BigUint> {
        let mut guard = 32;
        loop {
            let working = checked_bits(bits + guard)?;
            crate::runtime_costs::integer_bits(working + 16, self.budget, self.cancel)?;
            let root = self.scaled_root(working)?;
            let count = 2 * (working / 92 + 2);
            let even = self.partial_sum(0, count)?;
            let odd = self.append(&even, &self.term(count)?)?;
            let lower = self.scaled_ratio(&root, &odd, guard)?;
            let upper = self.scaled_ratio(&increment(&root)?, &even, guard)?;
            if lower == upper {
                return Ok(lower);
            }
            guard = checked_bits(guard * 2)?;
        }
    }
}

struct Sum {
    p: BigUint,
    q: BigUint,
    t: BigUint,
    negative: bool,
}

// Construct bounded leaf terms with the vendored fallible magnitude API,
// including on 32-bit hosts.
fn from_u128(n: u128) -> Result<BigUint> {
    let lower = BigUint::from(n as u32);
    if n <= u32::MAX as u128 {
        return Ok(lower);
    }
    sum(&shift(&from_u128(n >> 32)?, 32)?, &lower)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::sync::atomic::Ordering;
    #[test]
    fn dynamic_series_polls_host_cancellation() {
        let (token, polls) = Cancellation::after_polls(64);
        let precision = Precision {
            budget: None,
            cancel: Some(&token),
        };
        let err = precision.floor(140096).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Cancelled);
        assert_eq!(polls.0.load(Ordering::SeqCst), 64);
    }
}
