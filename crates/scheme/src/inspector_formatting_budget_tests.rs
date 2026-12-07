use super::*;
use crate::{ErrorKind, ResourceLimits};
use core::cell::Cell;

fn collector(allocation: u64, work: u64) -> Collector {
    Collector {
        state: Mutex::new(State::default()),
        budget: ResourceBudget::new(ResourceLimits {
            allocation_bytes: allocation,
            source_bytes: 0,
            snapshot_bytes: 0,
            work_units: work,
        })
        .unwrap(),
        cancellation: Cancellation::default(),
    }
}

struct Observed<'a>(&'a Cell<usize>);
impl fmt::Display for Observed<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.set(self.0.get() + 1);
        formatter.write_str("observed")
    }
}

#[test]
fn cancelled_format_does_not_enter_operand_formatter() {
    let collector = collector(1000, 1000);
    let calls = Cell::new(0);
    collector.cancellation.cancel();
    assert_eq!(
        collector
            .format(format_args!("{}", Observed(&calls)))
            .unwrap_err()
            .kind,
        ErrorKind::Cancelled
    );
    assert_eq!(calls.get(), 0);
}

#[test]
fn format_work_rejection_does_not_allocate_input() {
    let collector = collector(1 << 20, 10);
    let value = "x".repeat(65536);
    assert_eq!(
        collector.format(format_args!("{value}")).unwrap_err().kind,
        ErrorKind::Resource
    );
    assert_eq!(collector.budget.usage().allocation_bytes, 0);
}

#[test]
fn format_allocation_rejection_does_not_consume_work() {
    let collector = collector(10, 1 << 20);
    let value = "x".repeat(65536);
    assert_eq!(
        collector.format(format_args!("{value}")).unwrap_err().kind,
        ErrorKind::Resource
    );
    assert_eq!(collector.budget.usage().work_units, 0);
}

#[test]
fn failed_first_fragment_does_not_visit_following_operand() {
    let collector = collector(1000, 1);
    let calls = Cell::new(0);
    assert!(
        collector
            .format(format_args!("prefix:{}", Observed(&calls)))
            .is_err()
    );
    assert_eq!(calls.get(), 0);
}

#[test]
fn formatted_text_keeps_utf8_and_debug_representation() {
    let collector = collector(1000, 1000);
    let text = "a\u{1f600}";
    let result = collector
        .format(format_args!("name:{text} {text:?} {}", 123))
        .unwrap();
    assert_eq!(result, alloc::format!("name:{text} {text:?} {}", 123));
    assert_eq!(collector.budget.usage().work_units, result.len() as u64);
    assert_eq!(
        collector.budget.usage().allocation_bytes,
        result.len() as u64
    );
}
