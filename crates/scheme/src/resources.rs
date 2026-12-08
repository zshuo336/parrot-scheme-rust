use crate::{Error, ErrorKind, Result};
#[cfg(not(feature = "std"))]
use spin::Mutex;
#[cfg(feature = "std")]
use std::sync::Mutex;
use triomphe::Arc;

/// 与宿主堆布局无关的累计逻辑配额；回收对象不会退还额度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceLimits {
    pub allocation_bytes: u64,
    pub source_bytes: u64,
    pub snapshot_bytes: u64,
    pub work_units: u64,
}
impl Default for ResourceLimits {
    fn default() -> Self {
        Self {
            allocation_bytes: 256 << 20,
            source_bytes: 16 << 20,
            snapshot_bytes: 32 << 20,
            work_units: 1_000_000_000,
        }
    }
}
impl ResourceLimits {
    pub fn validate(&self) -> Result<()> {
        if self.allocation_bytes == 0
            || self.work_units == 0
            || self.source_bytes > self.allocation_bytes
            || self.snapshot_bytes > self.allocation_bytes
        {
            return Err(Error::try_message(
                ErrorKind::Range,
                "Invalid cumulative resource limits",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResourceUsage {
    pub allocation_bytes: u64,
    pub source_bytes: u64,
    pub snapshot_bytes: u64,
    pub work_units: u64,
}

/// 账本显式归属执行实例；std 允许转移整个 VM 的所有权，不使用线程局部状态。
#[derive(Clone, Debug)]
pub(crate) struct ResourceBudget(SharedLedger);
type SharedLedger = Arc<Mutex<Ledger>>;
#[derive(Debug)]
struct Ledger {
    limits: ResourceLimits,
    usage: ResourceUsage,
}
impl ResourceBudget {
    #[cfg(all(test, feature = "std"))]
    pub(crate) fn same_ledger(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    pub fn new(limits: ResourceLimits) -> Result<Self> {
        limits.validate()?;
        let ledger = Ledger {
            limits,
            usage: ResourceUsage::default(),
        };
        let shared = Arc::try_new(Mutex::new(ledger))
            .map_err(|_| Error::allocation_failed("Resource ledger allocation failed"))?;
        Ok(Self(shared))
    }
    fn with_ledger<T>(&self, operation: impl FnOnce(&mut Ledger) -> T) -> T {
        #[cfg(feature = "std")]
        let mut ledger = self.0.lock().unwrap_or_else(|poison| poison.into_inner());
        #[cfg(not(feature = "std"))]
        let mut ledger = self.0.lock();
        operation(&mut ledger)
    }
    // Only the standalone reader owns this ledger. Host-owned ledgers are cumulative.
    pub(crate) fn reset_reader_usage(&mut self) {
        self.with_ledger(|ledger| ledger.usage = ResourceUsage::default());
    }
    pub fn usage(&self) -> ResourceUsage {
        self.with_ledger(|ledger| ledger.usage)
    }
    pub(crate) fn reserve(&self, bytes: u64, source: u64, snapshot: u64, work: u64) -> Result<()> {
        self.with_ledger(|ledger| {
            for (requested, used, maximum, message) in [
                (
                    bytes,
                    ledger.usage.allocation_bytes,
                    ledger.limits.allocation_bytes,
                    "Allocation budget exhausted",
                ),
                (
                    source,
                    ledger.usage.source_bytes,
                    ledger.limits.source_bytes,
                    "Source budget exhausted",
                ),
                (
                    snapshot,
                    ledger.usage.snapshot_bytes,
                    ledger.limits.snapshot_bytes,
                    "Continuation snapshot budget exhausted",
                ),
                (
                    work,
                    ledger.usage.work_units,
                    ledger.limits.work_units,
                    "Work budget exhausted",
                ),
            ] {
                if requested > maximum - used {
                    return Err(Error::try_message(ErrorKind::Resource, message));
                }
            }
            ledger.usage.allocation_bytes += bytes;
            ledger.usage.source_bytes += source;
            ledger.usage.snapshot_bytes += snapshot;
            ledger.usage.work_units += work;
            Ok(())
        })
    }
    pub fn allocate(&self, bytes: u64) -> Result<()> {
        self.reserve(bytes, 0, 0, 0)
    }
    pub fn work(&self, units: u64) -> Result<()> {
        self.reserve(0, 0, 0, units)
    }
    pub fn snapshot(&self, bytes: u64, work: u64) -> Result<()> {
        self.reserve(bytes, 0, bytes, work)
    }
    pub fn source(&self, name: &str, text: &str, token: &crate::Cancellation) -> Result<()> {
        let utf16_count = |s: &str| -> Result<usize> {
            let mut count = 0;
            for chunk in crate::source::scan_chunks(s) {
                token.check()?;
                count += chunk.encode_utf16().count();
            }
            Ok(count)
        };
        let name_length = utf16_count(name)?;
        let text_length = utf16_count(text)?;
        token.check()?;
        self.reserve_source(name_length, text.len(), text_length)
    }
    pub fn source_shape(&self, name: &str, utf8_bytes: usize, utf16_length: usize) -> Result<()> {
        self.reserve_source(name.encode_utf16().count(), utf8_bytes, utf16_length)
    }
    fn reserve_source(
        &self,
        name_length: usize,
        utf8_bytes: usize,
        utf16_length: usize,
    ) -> Result<()> {
        let bytes = 128u64
            .saturating_add(utf8_bytes as u64)
            .saturating_add((utf16_length as u64).saturating_mul(2))
            .saturating_add((name_length as u64).saturating_mul(2));
        self.reserve(bytes, utf8_bytes as u64, 0, utf16_length as u64)
    }
    pub fn check_allocation(&self, bytes: u64) -> Result<()> {
        self.with_ledger(|ledger| {
            if bytes > ledger.limits.allocation_bytes - ledger.usage.allocation_bytes {
                Err(Error::try_message(
                    ErrorKind::Resource,
                    "Allocation budget exhausted",
                ))
            } else {
                Ok(())
            }
        })
    }
    pub(crate) fn check_work(&self, units: u64) -> Result<()> {
        self.with_ledger(|ledger| {
            if units > ledger.limits.work_units - ledger.usage.work_units {
                Err(Error::try_message(
                    ErrorKind::Resource,
                    "Work budget exhausted",
                ))
            } else {
                Ok(())
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejected_budget_operations_preserve_usage_and_diagnostic_priority() {
        let limits = ResourceLimits {
            allocation_bytes: 200,
            source_bytes: 8,
            snapshot_bytes: 4,
            work_units: 20,
        };
        let budget = ResourceBudget::new(limits).unwrap();
        budget.reserve(8, 2, 2, 10).unwrap();
        let before = budget.usage();
        for (result, expected) in [
            (budget.reserve(193, 7, 3, 11), "Allocation budget exhausted"),
            (budget.reserve(1, 7, 3, 11), "Source budget exhausted"),
            (
                budget.snapshot(3, 11),
                "Continuation snapshot budget exhausted",
            ),
            (budget.reserve(1, 1, 1, 11), "Work budget exhausted"),
            (budget.check_allocation(193), "Allocation budget exhausted"),
            (budget.check_work(11), "Work budget exhausted"),
        ] {
            let error = result.unwrap_err();
            assert_eq!(error.kind, ErrorKind::Resource);
            assert_eq!(error.message, expected);
            assert_eq!(budget.usage(), before);
        }
        let error = ResourceLimits {
            work_units: 0,
            ..limits
        }
        .validate()
        .unwrap_err();
        assert_eq!(error.kind, ErrorKind::Range);
        assert_eq!(error.message, "Invalid cumulative resource limits");
    }
    #[test]
    fn failed_reservations_are_atomic_and_overflow_safe() {
        for maximum in [i64::MAX as u64, u64::MAX] {
            let budget = ResourceBudget::new(ResourceLimits {
                allocation_bytes: maximum,
                source_bytes: 4,
                snapshot_bytes: 40,
                work_units: 10,
            })
            .unwrap();
            budget.allocate(maximum - 10).unwrap();
            assert!(budget.allocate(11).is_err());
            assert_eq!(budget.usage().allocation_bytes, maximum - 10);
            budget.allocate(10).unwrap();
            assert_eq!(budget.usage().allocation_bytes, maximum);
            assert!(budget.snapshot(1, 0).is_err());
            assert_eq!(budget.usage().snapshot_bytes, 0);
        }
    }
    #[test]
    fn source_and_snapshot_share_allocation_without_partial_consumption() {
        let budget = ResourceBudget::new(ResourceLimits {
            allocation_bytes: 1000,
            source_bytes: 4,
            snapshot_bytes: 40,
            work_units: 10,
        })
        .unwrap();
        let token = crate::Cancellation::default();
        budget.source("x", "\u{1f600}", &token).unwrap();
        assert_eq!(budget.usage().source_bytes, 4);
        let used = budget.usage();
        assert!(budget.source("x", "a", &token).is_err());
        assert_eq!(budget.usage(), used);
        budget.snapshot(40, 0).unwrap();
        assert_eq!(budget.usage().allocation_bytes, used.allocation_bytes + 40);
        assert!(budget.snapshot(1, 0).is_err());
        assert_eq!(budget.usage().snapshot_bytes, 40);
        budget.work(8).unwrap();
        assert!(budget.work(1).is_err());
        assert_eq!(budget.usage().work_units, 10);
    }
    #[test]
    fn work_reservations_are_atomic_overflow_safe_and_independent() {
        for maximum in [i64::MAX as u64, u64::MAX] {
            let budget = ResourceBudget::new(ResourceLimits {
                allocation_bytes: 100,
                source_bytes: 0,
                snapshot_bytes: 0,
                work_units: maximum,
            })
            .unwrap();
            budget.work(maximum - 1).unwrap();
            let error = budget.work(2).unwrap_err();
            assert_eq!(error.kind, ErrorKind::Resource);
            assert!(error.message.contains("Work"));
            assert_eq!(budget.usage().work_units, maximum - 1);
            budget.work(1).unwrap();
            assert!(budget.work(1).is_err());
            assert_eq!(budget.usage().allocation_bytes, 0);
        }
    }
    #[test]
    fn container_imports_reserve_before_constructing_managed_values() {
        use crate::{Datum, Vm};
        use alloc::{string::String, vec};
        for datum in [
            Datum::String(String::from("a").repeat(1000)),
            Datum::Bytevector(vec![0; 1000]),
            Datum::Symbol(String::from("a").repeat(1000)),
            Datum::list(vec![Datum::Boolean(true); 1000]),
            Datum::Vector(vec![Datum::Boolean(true); 100000]),
        ] {
            let mut vm = Vm::default();
            let allocation = if matches!(&datum, Datum::Vector(_)) {
                1000
            } else {
                500
            };
            let budget = ResourceBudget::new(ResourceLimits {
                allocation_bytes: allocation,
                source_bytes: 0,
                snapshot_bytes: 0,
                work_units: 1_000_000,
            })
            .unwrap();
            vm.attach_budget(Some(budget.clone()));
            let live = vm.heap.live;
            let error = vm.import_value(&datum, true).unwrap_err();
            assert_eq!(error.kind, ErrorKind::Resource);
            assert!(error.message.contains("Allocation"), "{error:?}");
            assert_eq!(vm.heap.live, live);
            assert!(budget.usage().allocation_bytes <= allocation);
        }
    }
    #[cfg(feature = "std")]
    #[test]
    fn explicit_owners_are_independent_and_do_not_propagate_to_threads() {
        let policy = ResourceLimits {
            allocation_bytes: 1000,
            source_bytes: 0,
            snapshot_bytes: 0,
            work_units: u64::MAX,
        };
        let outer = ResourceBudget::new(policy).unwrap();
        let inner = ResourceBudget::new(policy).unwrap();
        outer.work(1).unwrap();
        {
            let nested = inner.clone();
            nested.allocate(5).unwrap();
            nested.work(7).unwrap();
        }
        let worker = std::thread::spawn(move || {
            let independent = ResourceBudget::new(policy).unwrap();
            assert_eq!(independent.usage(), ResourceUsage::default());
            independent.work(u64::MAX).unwrap();
            assert_eq!(independent.usage().allocation_bytes, 0);
        });
        worker.join().unwrap();
        outer.allocate(7).unwrap();
        assert_eq!(outer.usage().allocation_bytes, 7);
        assert_eq!(inner.usage().allocation_bytes, 5);
        assert_eq!(outer.usage().work_units, 1);
        assert_eq!(inner.usage().work_units, 7);
    }
}
