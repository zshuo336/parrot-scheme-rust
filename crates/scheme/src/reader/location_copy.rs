use super::{Datum, boxed_tail, check_reader_work, location_copy_error};
use crate::{Cancellation, Result, resources::ResourceBudget};
use alloc::{boxed::Box, string::String, vec::Vec};
use core::task::Poll;

#[derive(Default)]
pub(crate) struct LocationCopy {
    frames: Vec<CopyFrame>,
    leaf: Option<LeafBuffer>,
}

struct CopyFrame {
    tail_filled: bool,
    items: Vec<Datum>,
    tail: Option<Box<Datum>>,
}

impl CopyFrame {
    fn next<'a>(&self, parent: &'a Datum) -> Option<&'a Datum> {
        let (items, tail) = parent.sequence().expect("location copy container");
        items
            .get(self.items.len())
            .or(tail.filter(|_| !self.tail_filled))
    }

    fn store(&mut self, parent: &Datum, child: Datum) {
        let (items, _) = parent.sequence().expect("location copy container");
        if self.items.len() < items.len() {
            self.items.push(child);
        } else {
            **self.tail.as_mut().expect("reserved dotted tail") = child;
            self.tail_filled = true;
        }
    }
}

impl LocationCopy {
    pub(super) fn retire(&mut self, steps: &mut usize) -> bool {
        if self.leaf.is_some() {
            if *steps == 0 {
                return false;
            }
            self.leaf = None;
            *steps -= 1;
        }
        while let Some(frame) = self.frames.last_mut() {
            if !super::retirement::items(&mut frame.items, steps)
                || !super::retirement::tail(&mut frame.tail, steps)
                || *steps == 0
            {
                return false;
            }
            self.frames.pop();
            *steps -= 1;
        }
        true
    }

    fn enter(
        &mut self,
        items: &[Datum],
        tail: Option<&Datum>,
        budget: Option<&ResourceBudget>,
    ) -> Result<()> {
        let count = items.len().saturating_add(usize::from(tail.is_some())) as u64;
        if let Some(budget) = budget {
            budget.reserve(
                count.saturating_mul(core::mem::size_of::<Datum>() as u64),
                0,
                0,
                count,
            )?;
        }
        self.frames.try_reserve(1).map_err(location_copy_error)?;
        let mut copy = Vec::new();
        copy.try_reserve_exact(items.len())
            .map_err(location_copy_error)?;
        self.frames.push(CopyFrame {
            items: copy,
            // Reserve the output slot before the potentially large child is built.
            tail: tail.map(|_| boxed_tail(Datum::Unspecified)).transpose()?,
            tail_filled: false,
        });
        Ok(())
    }

    pub(crate) fn read(
        &mut self,
        root: &Datum,
        cancellation: Option<&Cancellation>,
        budget: Option<&ResourceBudget>,
        remaining: &mut usize,
    ) -> Result<Poll<Datum>> {
        let Some((items, tail)) = root.sequence() else {
            return root.copy_leaf(&mut self.leaf, cancellation, budget, remaining);
        };
        let mut ancestors = Vec::new();
        let mut parent = root;
        if self.frames.is_empty() {
            self.enter(items, tail, budget)?;
        } else {
            // 部分输出的长度也是下一个源元素的索引。跨调用无需保存源树引用。
            let depth = self.frames.len() - 1;
            ancestors
                .try_reserve_exact(depth)
                .map_err(location_copy_error)?;
            for frame in &self.frames[..depth] {
                ancestors.push(parent);
                parent = frame.next(parent).expect("location copy path");
            }
        }
        let mut visited = 0;
        loop {
            let frame = self.frames.last_mut().expect("location copy root");
            if let Some(child) = frame.next(parent) {
                if self.leaf.is_none() {
                    if *remaining == 0 {
                        return Ok(Poll::Pending);
                    }
                    *remaining -= 1;
                    visited += 1;
                    check_reader_work(cancellation, visited)?;
                }
                if let Some((items, tail)) = child.sequence() {
                    ancestors.try_reserve(1).map_err(location_copy_error)?;
                    ancestors.push(parent);
                    self.enter(items, tail, budget)?;
                    parent = child;
                } else {
                    let Poll::Ready(value) =
                        child.copy_leaf(&mut self.leaf, cancellation, budget, remaining)?
                    else {
                        return Ok(Poll::Pending);
                    };
                    frame.store(parent, value);
                }
            } else {
                // The outermost return is constant work. Charge each attachment
                // to an enclosing frame so a deep subtree can yield on its way out.
                if self.frames.len() > 1 {
                    if *remaining == 0 {
                        return Ok(Poll::Pending);
                    }
                    *remaining -= 1;
                    visited += 1;
                    check_reader_work(cancellation, visited)?;
                }
                let frame = self.frames.pop().unwrap();
                let value = match parent {
                    Datum::List(_, _) => Datum::List(frame.items, frame.tail),
                    Datum::Vector(_) => Datum::Vector(frame.items),
                    _ => unreachable!(),
                };
                let Some(outer) = ancestors.pop() else {
                    return Ok(Poll::Ready(value));
                };
                parent = outer;
                self.frames.last_mut().unwrap().store(parent, value);
            }
        }
    }
}

enum LeafBuffer {
    Text(String),
    Bytes(Vec<u8>),
}

const COPY_BYTES: usize = 4096;

impl Datum {
    pub(super) fn sequence(&self) -> Option<(&[Datum], Option<&Datum>)> {
        match self {
            Self::List(items, tail) => Some((items, tail.as_deref())),
            Self::Vector(items) => Some((items, None)),
            _ => None,
        }
    }

    fn copy_leaf(
        &self,
        partial: &mut Option<LeafBuffer>,
        cancellation: Option<&Cancellation>,
        budget: Option<&ResourceBudget>,
        remaining: &mut usize,
    ) -> Result<Poll<Self>> {
        let bytes = match self {
            Self::String(s) | Self::Symbol(s) => s.len(),
            Self::Bytevector(bytes) => bytes.len(),
            Self::Number(number) => number.bytes(),
            _ => 0,
        };
        if partial.is_none() {
            if let Some(budget) = budget.filter(|_| bytes > 0) {
                budget.reserve(bytes as u64, 0, 0, bytes as u64)?;
            }
            *partial = Some(match self {
                Self::String(_) | Self::Symbol(_) => {
                    let mut text = String::new();
                    text.try_reserve_exact(bytes).map_err(location_copy_error)?;
                    LeafBuffer::Text(text)
                }
                Self::Bytevector(_) => {
                    let mut copy = Vec::new();
                    copy.try_reserve_exact(bytes).map_err(location_copy_error)?;
                    LeafBuffer::Bytes(copy)
                }
                Self::Unspecified => return Ok(Poll::Ready(Self::Unspecified)),
                Self::Boolean(b) => return Ok(Poll::Ready(Self::Boolean(*b))),
                Self::Character(c) => return Ok(Poll::Ready(Self::Character(*c))),
                Self::Number(number) => return Ok(Poll::Ready(Self::Number(number.try_copy()?))),
                Self::List(..) | Self::Vector(_) => unreachable!(),
            });
        }
        // 短叶子沿用所属语法节点的一步。长叶子每片单独消耗一步。
        loop {
            if bytes > COPY_BYTES {
                if *remaining == 0 {
                    return Ok(Poll::Pending);
                }
                if let Some(token) = cancellation {
                    token.check()?;
                }
                *remaining -= 1;
            }
            match (partial.as_mut().unwrap(), self) {
                (LeafBuffer::Text(buffer), Self::String(text) | Self::Symbol(text)) => {
                    let start = buffer.len();
                    let mut end = start.saturating_add(COPY_BYTES).min(text.len());
                    while !text.is_char_boundary(end) {
                        end -= 1;
                    }
                    buffer.push_str(&text[start..end]);
                    if end == text.len() {
                        let value = core::mem::take(buffer);
                        *partial = None;
                        return Ok(Poll::Ready(if matches!(self, Self::String(_)) {
                            Self::String(value)
                        } else {
                            Self::Symbol(value)
                        }));
                    }
                }
                (LeafBuffer::Bytes(buffer), Self::Bytevector(bytes)) => {
                    let start = buffer.len();
                    let end = start.saturating_add(COPY_BYTES).min(bytes.len());
                    buffer.extend_from_slice(&bytes[start..end]);
                    if end == bytes.len() {
                        let value = core::mem::take(buffer);
                        *partial = None;
                        return Ok(Poll::Ready(Self::Bytevector(value)));
                    }
                }
                _ => unreachable!("location copy leaf"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ErrorKind, ResourceLimits};

    #[test]
    fn deep_location_copy_can_yield_while_unwinding_the_subtree() {
        const DEPTH: usize = 96;
        let mut root = Datum::Boolean(true);
        for depth in 0..DEPTH {
            root = match depth % 3 {
                0 => Datum::Vector(alloc::vec![root]),
                1 => Datum::List(alloc::vec![root], None),
                _ => Datum::List(alloc::vec![], Some(Box::new(root))),
            };
        }
        let budget = ResourceBudget::new(ResourceLimits::default()).unwrap();
        let mut cursor = LocationCopy::default();
        let mut descent = DEPTH;
        assert!(
            cursor
                .read(&root, None, Some(&budget), &mut descent)
                .unwrap()
                .is_pending()
        );
        assert_eq!(cursor.frames.len(), DEPTH);
        let charged = budget.usage();
        for quantum in [1, 3, 11, 7].into_iter().cycle() {
            let mut remaining = quantum;
            let before = cursor.frames.len();
            let result = cursor
                .read(&root, None, Some(&budget), &mut remaining)
                .unwrap();
            assert_eq!(
                before - cursor.frames.len(),
                quantum - remaining + usize::from(result.is_ready())
            );
            assert_eq!(budget.usage(), charged);
            if let Poll::Ready(value) = result {
                assert_eq!(value, root);
                assert!(cursor.frames.is_empty());
                break;
            }
            assert_eq!(remaining, 0);
            assert!(cursor.frames.len() < before);
        }
    }

    #[test]
    fn wide_leaf_copy_yields_and_charges_each_payload_once() {
        let text = alloc::format!("{}🦜{}", "a".repeat(4095), "λ".repeat(3000));
        let bytes = (0..10097).map(|i| (i % 251) as u8).collect();
        for leaf in [
            Datum::String(text.clone()),
            Datum::Symbol(text.clone()),
            Datum::Bytevector(bytes),
        ] {
            for root in [
                leaf.clone(),
                Datum::List(
                    alloc::vec![Datum::Boolean(true)],
                    Some(Box::new(Datum::Vector(alloc::vec![leaf.clone()]))),
                ),
            ] {
                let budget = ResourceBudget::new(ResourceLimits::default()).unwrap();
                let mut cursor = LocationCopy::default();
                let mut yields = 0;
                let result = loop {
                    match cursor.read(&root, None, Some(&budget), &mut 1).unwrap() {
                        Poll::Pending => {
                            yields += 1;
                            assert!(yields < 100);
                        }
                        Poll::Ready(result) => break result,
                    }
                };
                assert_eq!(result, root);
                assert!(yields >= 2);
                if root.sequence().is_none() {
                    let size = match &root {
                        Datum::String(s) | Datum::Symbol(s) => s.len(),
                        Datum::Bytevector(b) => b.len(),
                        _ => unreachable!(),
                    } as u64;
                    assert_eq!(budget.usage().allocation_bytes, size);
                    assert_eq!(budget.usage().work_units, size);
                } else {
                    let reference = ResourceBudget::new(ResourceLimits::default()).unwrap();
                    let mut unlimited = usize::MAX;
                    assert!(
                        LocationCopy::default()
                            .read(&root, None, Some(&reference), &mut unlimited)
                            .unwrap()
                            .is_ready()
                    );
                    assert_eq!(budget.usage(), reference.usage());
                }
            }
        }
    }

    #[test]
    fn wide_leaf_copy_observes_cancellation_during_synchronous_copy() {
        let root = Datum::String("🦜".repeat(8192));
        let token = Cancellation::after_polls(2).0;
        let error = root.copy_for_location(Some(&token)).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Cancelled);
        assert_eq!(root.copy_for_location(None).unwrap(), root);
    }
    #[test]
    fn wide_leaf_submission_can_be_abandoned_or_cancelled_mid_copy() {
        use crate::{DatumReader, Limits, Vm};
        use core::num::NonZeroUsize;
        let source = alloc::format!(r#"(set! retained 0) '("{}")"#, "🦜".repeat(8192));
        let mut reader = DatumReader::new("leaf.ss", &source, Limits::default()).unwrap();
        let mut forms = Vec::new();
        let mut calls = 0;
        loop {
            assert!(
                reader
                    .read_forms(&mut forms, NonZeroUsize::MIN, true)
                    .unwrap()
                    .is_pending()
            );
            calls += 1;
            assert!(calls < 1000);
            if reader.pending.as_ref().is_some_and(|(_, state)| matches!(&state.copy.leaf, Some(LeafBuffer::Text(buf)) if !buf.is_empty())) {
                break;
            }
        }
        for cancel in [false, true] {
            let mut vm = Vm::default();
            vm.eval("(define retained 41)").unwrap();
            let token = Cancellation::default();
            vm.set_cancellation(token.clone()).unwrap();
            let mut sub = vm.prepare_named("leaf.ss", &source).unwrap();
            for _ in 0..calls {
                assert!(sub.read_slice(NonZeroUsize::MIN).unwrap().is_pending());
            }
            if cancel {
                token.cancel();
                assert_eq!(
                    sub.read_slice(NonZeroUsize::MIN).unwrap_err().kind,
                    ErrorKind::Cancelled
                );
            }
            let mut retire_calls = 0;
            while sub.discard_slice(NonZeroUsize::MIN).is_pending() {
                retire_calls += 1;
                assert!(retire_calls < 100);
            }
            assert!(retire_calls > 0);
            drop(sub);
            vm.set_cancellation(Cancellation::default()).unwrap();
            assert_eq!(vm.eval("(+ retained 1)").unwrap().values, ["42"]);
        }
    }
}
