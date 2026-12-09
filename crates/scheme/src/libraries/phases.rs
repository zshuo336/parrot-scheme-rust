use crate::{Cancellation, Error, Result};
use alloc::{collections::BinaryHeap, vec::Vec};
use core::cmp::{Ordering, Reverse};
use num_bigint::{BigInt, Sign};
use num_traits::ToPrimitive;
use triomphe::Arc;

static STANDARD: [BigInt; 2] = [BigInt::ZERO, BigInt::ONE];

/// Phases are immutable once attached to a binding. Most imports use run and/or expand.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) enum Phases {
    #[default]
    Empty,
    Run,
    Expand,
    RunExpand,
    Levels(Arc<Vec<BigInt>>),
}

fn storage_error<T>(_: T) -> Error {
    Error::allocation_failed("Cannot allocate import phase storage")
}

impl Phases {
    pub(crate) fn as_slice(&self) -> &[BigInt] {
        match self {
            Self::Empty => &[],
            Self::Run => &STANDARD[..1],
            Self::Expand => &STANDARD[1..],
            Self::RunExpand => &STANDARD,
            Self::Levels(levels) => levels,
        }
    }

    pub(crate) fn from_levels(mut levels: Vec<BigInt>) -> Result<Self> {
        levels.sort_unstable();
        levels.dedup();
        Self::from_sorted(levels)
    }

    fn from_sorted(levels: Vec<BigInt>) -> Result<Self> {
        Ok(match levels.as_slice() {
            [] => Self::Empty,
            [n] if n == &STANDARD[0] => Self::Run,
            [n] if n == &STANDARD[1] => Self::Expand,
            both if both == STANDARD => Self::RunExpand,
            _ => Self::Levels(Arc::try_new(levels).map_err(storage_error)?),
        })
    }

    pub(crate) fn union(&self, other: &Self) -> Result<Self> {
        let left = self.as_slice();
        let right = other.as_slice();
        if core::ptr::eq(left, right) || right.iter().all(|n| left.binary_search(n).is_ok()) {
            return Ok(self.clone());
        }
        if left.iter().all(|n| right.binary_search(n).is_ok()) {
            return Ok(other.clone());
        }
        if matches!(
            (self, other),
            (Self::Run, Self::Expand) | (Self::Expand, Self::Run)
        ) {
            return Ok(Self::RunExpand);
        }
        let mut levels = Vec::new();
        levels
            .try_reserve_exact(left.len().saturating_add(right.len()))
            .map_err(storage_error)?;
        for n in left.iter().chain(right) {
            levels.push(crate::number::copy_integer(n)?);
        }
        Self::from_levels(levels)
    }

    pub(crate) fn shifted(&self, shifts: &Self, cancellation: &Cancellation) -> Result<Self> {
        if matches!(self, Self::Empty) || matches!(shifts, Self::Empty) {
            return Ok(Self::Empty);
        }
        if matches!(shifts, Self::Run) {
            return Ok(self.clone());
        }
        if matches!(self, Self::Run) {
            return Ok(shifts.clone());
        }
        let (mut rows, mut columns) = (self.as_slice(), shifts.as_slice());
        if rows.len() > columns.len() {
            core::mem::swap(&mut rows, &mut columns);
        }
        // Each row of sums is already sorted. Merge them without storing their whole product.
        let mut heads = BinaryHeap::new();
        heads.try_reserve_exact(rows.len()).map_err(storage_error)?;
        for (row, level) in rows.iter().enumerate() {
            cancellation.check()?;
            heads.push(Reverse((add_levels(level, &columns[0])?, row, 0)));
        }
        let mut sums = Vec::new();
        while let Some(Reverse((value, row, column))) = heads.pop() {
            cancellation.check()?;
            if sums.last() != Some(&value) {
                sums.try_reserve(1).map_err(storage_error)?;
                sums.push(value);
            }
            let next = column + 1;
            if let Some(shift) = columns.get(next) {
                heads.push(Reverse((add_levels(&rows[row], shift)?, row, next)));
            }
        }
        Self::from_sorted(sums)
    }
}

fn add_levels(left: &BigInt, right: &BigInt) -> Result<BigInt> {
    if let (Some(a), Some(b)) = (left.to_i32(), right.to_i32()) {
        if let Some(sum) = a.checked_add(b) {
            return Ok(BigInt::new_const(sum));
        }
    }
    if left.sign() == Sign::NoSign {
        return crate::number::copy_integer(right);
    }
    if right.sign() == Sign::NoSign {
        return crate::number::copy_integer(left);
    }
    if left.sign() == right.sign() {
        let magnitude = crate::checked_magnitude::sum(left.magnitude(), right.magnitude())?;
        return Ok(BigInt::from_biguint(left.sign(), magnitude));
    }
    let (larger, smaller) = match left.magnitude().cmp(right.magnitude()) {
        Ordering::Less => (right, left),
        Ordering::Greater => (left, right),
        Ordering::Equal => return Ok(BigInt::ZERO),
    };
    let difference = crate::checked_magnitude::difference(larger.magnitude(), smaller.magnitude())?;
    Ok(BigInt::from_biguint(larger.sign(), difference))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{collections::BTreeSet, vec};

    #[test]
    fn shifted_levels_match_signed_arithmetic_and_deduplicate_large_overlaps() {
        let wide = BigInt::ONE << 640usize;
        let left = Phases::from_levels(vec![-&wide, BigInt::from(-3), BigInt::ZERO, wide.clone()])
            .unwrap();
        let right = Phases::from_levels(vec![
            -&wide,
            BigInt::from(3),
            &wide + 5,
            &wide + (BigInt::ONE << 129usize),
        ])
        .unwrap();
        let expected: BTreeSet<_> = left
            .as_slice()
            .iter()
            .flat_map(|a| right.as_slice().iter().map(move |b| a + b))
            .collect();
        let actual = left.shifted(&right, &Cancellation::default()).unwrap();
        assert!(actual.as_slice().iter().eq(expected.iter()));
        let many = Phases::from_levels((-128..=128).map(BigInt::from).collect()).unwrap();
        let sums = many.shifted(&many, &Cancellation::default()).unwrap();
        assert!(
            sums.as_slice()
                .iter()
                .cloned()
                .eq((-256..=256).map(BigInt::from))
        );
    }

    #[test]
    fn copied_custom_levels_and_identity_shifts_share_immutable_storage() {
        let original = Phases::from_levels(vec![BigInt::ZERO, BigInt::ONE << 4096usize]).unwrap();
        for copy in [
            original.clone(),
            original.union(&Phases::Run).unwrap(),
            original
                .shifted(&Phases::Run, &Cancellation::default())
                .unwrap(),
        ] {
            assert!(core::ptr::eq(original.as_slice(), copy.as_slice()));
        }
        let extended = original.union(&Phases::Expand).unwrap();
        assert_eq!(extended.as_slice().len(), 3);
        assert_eq!(original.as_slice().len(), 2);
    }
}
