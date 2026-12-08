use super::{Compound, Datum, DatumReader, Elements, LocatedDatum};
use alloc::{boxed::Box, vec::Vec};
use core::{num::NonZeroUsize, task::Poll};

// 在已有容器里由末端向前释放。取消和内存不足时无需为遍历再分配空间。
fn has_children(value: &Datum) -> bool {
    value
        .sequence()
        .is_some_and(|(items, tail)| !items.is_empty() || tail.is_some())
}

pub(super) fn contents(root: &mut Datum, steps: &mut usize) -> bool {
    while has_children(root) {
        if *steps == 0 {
            return false;
        }
        let mut node = &mut *root;
        loop {
            let children = match node {
                Datum::List(items, tail) if items.is_empty() => {
                    if has_children(tail.as_deref().expect("nonempty dotted tail")) {
                        node = tail.as_deref_mut().unwrap();
                        continue;
                    }
                    *tail = None;
                    break;
                }
                Datum::List(items, _) | Datum::Vector(items) => items,
                _ => unreachable!(),
            };
            if has_children(children.last().expect("nonempty sequence")) {
                node = children.last_mut().unwrap();
            } else {
                children.pop();
                break;
            }
        }
        *steps -= 1;
    }
    true
}

pub(super) fn items(values: &mut Vec<Datum>, steps: &mut usize) -> bool {
    while let Some(value) = values.last_mut() {
        if !contents(value, steps) || *steps == 0 {
            return false;
        }
        values.pop();
        *steps -= 1;
    }
    true
}

pub(super) fn tail(value: &mut Option<Box<Datum>>, steps: &mut usize) -> bool {
    if let Some(child) = value {
        if !contents(child, steps) || *steps == 0 {
            return false;
        }
        *value = None;
        *steps -= 1;
    }
    true
}

fn locations(roots: &mut Vec<LocatedDatum>, steps: &mut usize) -> bool {
    while !roots.is_empty() {
        if *steps == 0 {
            return false;
        }
        let mut siblings = &mut *roots;
        while !siblings.last().unwrap().children.is_empty() {
            siblings = &mut siblings.last_mut().unwrap().children;
        }
        if !contents(&mut siblings.last_mut().unwrap().value, steps) || *steps == 0 {
            return false;
        }
        siblings.pop();
        *steps -= 1;
    }
    true
}

impl DatumReader {
    pub(crate) fn retire_forms(
        &mut self,
        forms: &mut Vec<LocatedDatum>,
        limit: NonZeroUsize,
    ) -> Poll<()> {
        let mut steps = limit.get();
        if let Some((_, state)) = &mut self.pending {
            // Cleanup must still run after cancellation.
            if !state
                .retire_comment(&mut steps, None)
                .expect("no cancellation source")
            {
                return Poll::Pending;
            }
            while state.prefix_move.is_some() {
                if steps == 0 {
                    return Poll::Pending;
                }
                super::sequence_hint::PrefixMove::advance(
                    &mut state.prefix_move,
                    state.stack.last_mut().expect("sequence frame"),
                    &mut steps,
                );
            }
            if !state.copy.retire(&mut steps) {
                return Poll::Pending;
            }
            if let Some(item) = &mut state.attachment {
                if let Some((_, children)) = &mut item.location {
                    if !locations(children, &mut steps) {
                        return Poll::Pending;
                    }
                }
                if !contents(&mut item.value, &mut steps) || steps == 0 {
                    return Poll::Pending;
                }
                state.attachment = None;
                steps -= 1;
            }
            while let Some(frame) = state.stack.last_mut() {
                if !locations(&mut frame.children, &mut steps) {
                    return Poll::Pending;
                }
                if let Compound::Sequence {
                    values, tail: end, ..
                } = &mut frame.form
                {
                    if let Elements::List(seq) | Elements::Vector(seq) = values {
                        if !items(seq, &mut steps) {
                            return Poll::Pending;
                        }
                    }
                    if !tail(end, &mut steps) {
                        return Poll::Pending;
                    }
                }
                if steps == 0 {
                    return Poll::Pending;
                }
                state.stack.pop();
                steps -= 1;
            }
            self.pending = None;
        }
        if locations(forms, &mut steps) {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }
}
