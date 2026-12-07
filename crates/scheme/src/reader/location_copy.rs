use super::{Datum, boxed_tail, check_reader_work, copied_text, location_copy_error};
use crate::{Cancellation, Result, resources::ResourceBudget};
use alloc::{boxed::Box, vec::Vec};
use core::task::Poll;

#[derive(Default)]
pub(super) struct LocationCopy {
    frames: Vec<CopyFrame>,
}

struct CopyFrame {
    items: Vec<Datum>,
    tail: Option<Box<Datum>>,
}

impl CopyFrame {
    fn next<'a>(&self, parent: &'a Datum) -> Option<&'a Datum> {
        let (items, tail) = parent.sequence().expect("location copy container");
        items
            .get(self.items.len())
            .or(tail.filter(|_| self.tail.is_none()))
    }

    fn store(&mut self, parent: &Datum, child: Datum) -> Result<()> {
        let (items, _) = parent.sequence().expect("location copy container");
        if self.items.len() < items.len() {
            self.items.push(child);
        } else {
            self.tail = Some(boxed_tail(child)?);
        }
        Ok(())
    }
}

impl LocationCopy {
    pub(super) fn retire(&mut self, steps: &mut usize) -> bool {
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
            tail: None,
        });
        Ok(())
    }

    pub(super) fn read(
        &mut self,
        root: &Datum,
        cancellation: Option<&Cancellation>,
        budget: Option<&ResourceBudget>,
        remaining: &mut usize,
    ) -> Result<Poll<Datum>> {
        let Some((items, tail)) = root.sequence() else {
            return root.copy_leaf(budget).map(Poll::Ready);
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
                if *remaining == 0 {
                    return Ok(Poll::Pending);
                }
                *remaining -= 1;
                visited += 1;
                check_reader_work(cancellation, visited)?;
                if let Some((items, tail)) = child.sequence() {
                    ancestors.try_reserve(1).map_err(location_copy_error)?;
                    ancestors.push(parent);
                    self.enter(items, tail, budget)?;
                    parent = child;
                } else {
                    frame.store(parent, child.copy_leaf(budget)?)?;
                }
            } else {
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
                self.frames.last_mut().unwrap().store(parent, value)?;
            }
        }
    }
}

impl Datum {
    pub(super) fn sequence(&self) -> Option<(&[Datum], Option<&Datum>)> {
        match self {
            Self::List(items, tail) => Some((items, tail.as_deref())),
            Self::Vector(items) => Some((items, None)),
            _ => None,
        }
    }

    fn copy_leaf(&self, budget: Option<&ResourceBudget>) -> Result<Self> {
        if let Some(budget) = budget {
            let bytes = match self {
                Self::String(s) | Self::Symbol(s) => s.len(),
                Self::Bytevector(bytes) => bytes.len(),
                Self::Number(number) => number.bytes(),
                _ => 0,
            } as u64;
            if bytes > 0 {
                budget.reserve(bytes, 0, 0, bytes)?;
            }
        }
        Ok(match self {
            Self::Unspecified => Self::Unspecified,
            Self::Boolean(b) => Self::Boolean(*b),
            Self::Character(c) => Self::Character(*c),
            Self::String(s) => Self::String(copied_text(s)?),
            Self::Symbol(s) => Self::Symbol(copied_text(s)?),
            Self::Bytevector(bytes) => {
                let mut copy = Vec::new();
                copy.try_reserve_exact(bytes.len())
                    .map_err(location_copy_error)?;
                copy.extend_from_slice(bytes);
                Self::Bytevector(copy)
            }
            Self::Number(number) => Self::Number(number.try_copy()?),
            Self::List(..) | Self::Vector(_) => unreachable!(),
        })
    }
}
