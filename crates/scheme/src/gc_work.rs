use alloc::vec::Vec;

/// Counts stack frames and their payloads against one cancellation interval.
pub(crate) struct RootScan<'a> {
    cancellation: Option<&'a crate::Cancellation>,
    remaining: usize,
}
impl<'a> RootScan<'a> {
    pub fn new(cancellation: Option<&'a crate::Cancellation>) -> Self {
        Self {
            cancellation,
            remaining: 0,
        }
    }
    fn refill(&mut self) -> crate::Result<()> {
        if self.remaining == 0 {
            if let Some(token) = self.cancellation {
                token.check()?;
            }
            self.remaining = 64;
        }
        Ok(())
    }
    pub fn visit(&mut self) -> crate::Result<()> {
        self.refill()?;
        self.remaining -= 1;
        Ok(())
    }
    pub fn copy_iter<'b, T: Clone + 'b>(
        &mut self,
        out: &mut Worklist<T>,
        values: impl Iterator<Item = &'b T>,
    ) -> crate::Result<()> {
        out.check()?;
        if self.cancellation.is_none() {
            out.extend(values.cloned());
        } else {
            for value in values {
                self.visit()?;
                out.push(value.clone());
                out.check()?;
            }
        }
        out.check()
    }
    pub fn copy<T: Clone>(
        &mut self,
        out: &mut impl TraceSink<T>,
        mut values: &[T],
    ) -> crate::Result<()> {
        if self.cancellation.is_none() {
            out.extend_from_slice(values);
            return Ok(());
        }
        while !values.is_empty() {
            self.refill()?;
            let n = values.len().min(self.remaining);
            let (head, tail) = values.split_at(n);
            out.extend_from_slice(head);
            self.remaining -= n;
            values = tail;
        }
        Ok(())
    }
}

pub(crate) trait TraceSink<T: Clone> {
    fn push(&mut self, value: T);
    fn extend(&mut self, values: impl IntoIterator<Item = T>) {
        for value in values {
            self.push(value);
        }
    }
    fn extend_from_slice(&mut self, values: &[T]) {
        self.extend(values.iter().cloned());
    }
}

impl<T: Clone> TraceSink<T> for Vec<T> {
    fn push(&mut self, value: T) {
        Vec::push(self, value);
    }
}

// A failed trace is incomplete. The collector must discard every mark and
// return before sweeping either heap objects or compiled functions.
pub(crate) struct Worklist<T> {
    values: Vec<T>,
    failed: bool,
}
impl<T> Worklist<T> {
    pub(crate) fn new() -> Self {
        Self {
            values: Vec::new(),
            failed: false,
        }
    }
    fn reserve(&mut self, additional: usize) -> bool {
        if !self.failed && self.values.try_reserve(additional).is_err() {
            self.failed = true;
        }
        !self.failed
    }
    pub(crate) fn failed(&self) -> bool {
        self.failed
    }
    pub(crate) fn check(&self) -> crate::Result<()> {
        if self.failed() {
            return Err(crate::Error::allocation_failed(
                "GC trace workspace allocation failed",
            ));
        }
        Ok(())
    }
    pub(crate) fn pop(&mut self) -> Option<T> {
        self.values.pop()
    }
}
impl<T: Clone> TraceSink<T> for Worklist<T> {
    fn push(&mut self, value: T) {
        if self.reserve(1) {
            self.values.push(value);
        }
    }
    fn extend(&mut self, values: impl IntoIterator<Item = T>) {
        for value in values {
            self.push(value);
            if self.failed {
                break;
            }
        }
    }
    fn extend_from_slice(&mut self, values: &[T]) {
        if self.reserve(values.len()) {
            self.values.extend_from_slice(values);
        }
    }
}
#[cfg(test)]
impl<T> From<Vec<T>> for Worklist<T> {
    fn from(values: Vec<T>) -> Self {
        Self {
            values,
            failed: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_iterators_share_a_cancellation_interval_across_tables() {
        let token = crate::Cancellation::after_polls(2).0;
        let mut scan = RootScan::new(Some(&token));
        let mut work = Worklist::new();
        let values: Vec<_> = (0..256).collect();
        scan.copy_iter(&mut work, values[..17].iter()).unwrap();
        let error = scan.copy_iter(&mut work, values[17..].iter()).unwrap_err();
        assert_eq!(error.kind, crate::ErrorKind::Cancelled);
        assert_eq!(work.values, values[..64]);
        let mut failed = Worklist::<usize>::new();
        assert!(!failed.reserve(usize::MAX));
        let unused = values
            .iter()
            .inspect(|_| panic!("advanced source of a failed root trace"));
        let error = RootScan::new(None)
            .copy_iter(&mut failed, unused)
            .unwrap_err();
        assert_eq!(error.kind, crate::ErrorKind::Resource);
    }

    struct CancelAfterFirst {
        token: crate::Cancellation,
        copied: usize,
    }
    impl TraceSink<crate::heap::Value> for CancelAfterFirst {
        fn push(&mut self, _: crate::heap::Value) {
            self.copied += 1;
            if self.copied == 1 {
                self.token.cancel();
            }
        }
    }

    #[test]
    fn cancelled_operand_roots_stop_copying_within_one_block() {
        let token = crate::Cancellation::default();
        let frame = crate::vm::Frame::Preserve(alloc::vec![crate::heap::Value::Nil; 8192]);
        let mut sink = CancelAfterFirst {
            token: token.clone(),
            copied: 0,
        };
        let error = frame
            .roots(&mut sink, &mut RootScan::new(Some(&token)))
            .unwrap_err();
        assert_eq!(error.kind, crate::ErrorKind::Cancelled);
        assert!(
            (1..=64).contains(&sink.copied),
            "copied {} roots after first-root cancellation",
            sink.copied
        );
    }

    #[test]
    fn capacity_failure_is_sticky_and_preserves_queued_values() {
        let mut work = Worklist::new();
        work.push(42_u64);
        assert!(!work.reserve(usize::MAX));
        work.push(7);
        work.extend([8, 9]);
        work.extend_from_slice(&[10, 11]);
        assert!(work.failed());
        assert_eq!(work.pop(), Some(42));
        assert_eq!(work.pop(), None);
    }

    #[test]
    fn queues_single_and_batched_children_in_trace_order() {
        let mut work = Worklist::new();
        work.push(1);
        work.extend([2, 3]);
        work.extend_from_slice(&[4, 5]);
        for expected in (1..=5).rev() {
            assert_eq!(work.pop(), Some(expected));
        }
        assert_eq!(work.pop(), None);
        assert!(!work.failed());
    }
}
