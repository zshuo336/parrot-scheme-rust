//! 从 Reader 值构建编译器语法树，沿用提交者的步数预算和源码位置。
use super::{CompileSlice, Datum, RuntimeDatum, yield_to_host};
use crate::{Cancellation, Error, LocatedDatum, Result, SourceSpan};
use alloc::{boxed::Box, vec::Vec};
use core::{num::NonZeroUsize, task::Poll};

impl CompileSlice {
    pub(super) async fn copy_input(
        &mut self,
        value: &RuntimeDatum,
        cancel: &Cancellation,
    ) -> Result<RuntimeDatum> {
        let mut cursor = crate::reader::LocationCopy::default();
        loop {
            // 输入和副本已由 reserve_located_inputs / reserve_input_values_sliced 计费。
            if let Poll::Ready(copy) =
                cursor.read(value, Some(cancel), None, &mut self.remaining)?
            {
                return Ok(copy);
            }
            yield_to_host().await;
            cancel.check()?;
            self.remaining = self.steps.get();
        }
    }
}

struct Children<'a> {
    values: core::slice::Iter<'a, RuntimeDatum>,
    locations: core::slice::Iter<'a, LocatedDatum>,
    tail: Option<&'a RuntimeDatum>,
}

impl<'a> Children<'a> {
    fn next(&mut self) -> Option<(&'a RuntimeDatum, Option<&'a LocatedDatum>, bool)> {
        let (value, is_tail) = match self.values.next() {
            Some(value) => (value, false),
            None => (self.tail.take()?, true),
        };
        let location = self.locations.next();
        Some((
            location.map_or(value, |node| &node.value),
            location,
            is_tail,
        ))
    }
}

struct Sequence<'a> {
    children: Children<'a>,
    output: Vec<Datum>,
    tail: Option<Box<Datum>>,
    vector: bool,
    span: Option<SourceSpan>,
    is_tail: bool,
}

fn storage_error(_: alloc::collections::TryReserveError) -> Error {
    Error::allocation_failed("Cannot allocate compiler input syntax")
}

pub(super) async fn convert(
    value: &RuntimeDatum,
    location: Option<&LocatedDatum>,
    slice: &mut CompileSlice,
    cancel: &Cancellation,
) -> Result<Datum> {
    let mut stack: Vec<Sequence<'_>> = Vec::new();
    let mut input = Some((value, location, false));
    loop {
        slice.step(cancel).await?;
        let completed = if let Some((value, location, is_tail)) = input.take() {
            let span = location.map(|node| node.span.clone());
            let sequence = match value {
                RuntimeDatum::List(items, tail) => Some((items, tail.as_deref(), false)),
                RuntimeDatum::Vector(items) => Some((items, None, true)),
                _ => None,
            };
            if let Some((items, tail, vector)) = sequence {
                let children = Children {
                    values: items.iter(),
                    locations: location
                        .map_or(&[][..], |node| node.children.as_slice())
                        .iter(),
                    tail,
                };
                if is_tail && !vector {
                    // (a . (b . c)) 的后段直接写入外层列表，保留每个元素自己的位置。
                    let parent = stack.last_mut().expect("dotted list parent");
                    parent
                        .output
                        .try_reserve(items.len())
                        .map_err(storage_error)?;
                    parent.children = children;
                } else {
                    let mut output = Vec::new();
                    output
                        .try_reserve_exact(items.len())
                        .map_err(storage_error)?;
                    stack.try_reserve(1).map_err(storage_error)?;
                    stack.push(Sequence {
                        children,
                        output,
                        tail: None,
                        vector,
                        span,
                        is_tail,
                    });
                }
                None
            } else {
                let leaf = match value {
                    RuntimeDatum::Unspecified => Datum::Unspecified,
                    RuntimeDatum::Boolean(b) => Datum::Boolean(*b, span),
                    _ => match slice.copy_input(value, cancel).await? {
                        RuntimeDatum::Symbol(name) => Datum::Symbol(name, span),
                        copy => Datum::Literal(copy, span),
                    },
                };
                Some((leaf, is_tail))
            }
        } else {
            let frame = stack.last_mut().expect("unfinished syntax sequence");
            if let Some(child) = frame.children.next() {
                input = Some(child);
                continue;
            }
            let frame = stack.pop().unwrap();
            let datum = if frame.vector {
                Datum::Vector(frame.output, frame.span)
            } else {
                Datum::List(frame.output, frame.tail, frame.span)
            };
            Some((datum, frame.is_tail))
        };
        if let Some((datum, is_tail)) = completed {
            let Some(parent) = stack.last_mut() else {
                return Ok(datum);
            };
            if is_tail {
                parent.tail = Some(
                    <Box<_> as fallible_collections::FallibleBox<_>>::try_new(datum).map_err(
                        |_| Error::allocation_failed("Cannot allocate compiler input syntax tail"),
                    )?,
                );
            } else {
                parent.output.push(datum);
            }
        }
    }
}

fn program_form(node: &LocatedDatum) -> bool {
    !matches!(&node.value, RuntimeDatum::List(items, None)
        if matches!(items.first(), Some(RuntimeDatum::Symbol(name)) if name == "library"))
}

pub(super) async fn program(
    forms: &[RuntimeDatum],
    locations: &[LocatedDatum],
    use_locations: bool,
    steps: NonZeroUsize,
    cancel: &Cancellation,
) -> Result<Vec<Datum>> {
    let mut syntax = Vec::new();
    syntax
        .try_reserve_exact(forms.len())
        .map_err(storage_error)?;
    let mut slice = CompileSlice::new(steps);
    if use_locations {
        let mut count = 0;
        for node in locations {
            slice.step(cancel).await?;
            count += usize::from(program_form(node));
        }
        if count == forms.len() {
            for node in locations {
                slice.step(cancel).await?;
                if program_form(node) {
                    syntax.push(convert(&node.value, Some(node), &mut slice, cancel).await?);
                }
            }
            return Ok(syntax);
        }
    }
    for value in forms {
        syntax.push(convert(value, None, &mut slice, cancel).await?);
    }
    Ok(syntax)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DatumReader, ErrorKind, Limits, arithmetic_slice::finish};
    use core::{
        future::Future,
        pin::pin,
        task::{Context, Waker},
    };

    #[test]
    fn input_copy_can_cancel_within_a_single_utf8_leaf_and_retry() {
        let value = RuntimeDatum::String(alloc::format!(
            "{}🦜{}",
            "x".repeat(4095),
            "λ".repeat(40_000)
        ));
        let cancel = Cancellation::default();
        for located in [false, true] {
            let mut slice = CompileSlice::new(NonZeroUsize::MIN);
            {
                let future = async {
                    if located {
                        convert(&value, None, &mut slice, &cancel).await.map(|_| ())
                    } else {
                        slice.copy_input(&value, &cancel).await.map(|_| ())
                    }
                };
                let mut job = pin!(future);
                let mut cx = Context::from_waker(Waker::noop());
                for _ in 0..8 {
                    assert!(job.as_mut().poll(&mut cx).is_pending());
                }
                cancel.cancel();
                assert!(
                    matches!(job.as_mut().poll(&mut cx), Poll::Ready(Err(e)) if e.kind==ErrorKind::Cancelled)
                );
            }
            cancel.reset_owned();
            let result = finish(convert(&value, None, &mut slice, &cancel)).unwrap();
            assert_eq!(result.runtime().unwrap(), value);
        }
    }

    #[test]
    fn input_syntax_keeps_dotted_tail_spans_and_falls_back_for_missing_children() {
        let mut nodes = DatumReader::new("dotted.ss", "(a . (b . #(x y)))", Limits::default())
            .unwrap()
            .read_all()
            .unwrap();
        let mut node = nodes.pop().unwrap();
        let tail = node.children[1].children[1].clone();
        assert_eq!(tail.children.len(), 2);
        node.children[1].children[1].children.truncate(1);
        let cancel = Cancellation::default();
        let mut slice = CompileSlice::new(NonZeroUsize::MIN);
        let converted = finish(convert(&node.value, Some(&node), &mut slice, &cancel)).unwrap();
        let Datum::List(items, Some(dotted), span) = converted else {
            panic!("improper list")
        };
        assert_eq!(span.as_ref(), Some(&node.span));
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].source(), Some(&node.children[0].span));
        assert_eq!(items[1].source(), Some(&node.children[1].children[0].span));
        let Datum::Vector(children, vector_span) = *dotted else {
            panic!("vector tail")
        };
        assert_eq!(vector_span.as_ref(), Some(&tail.span));
        assert_eq!(children[0].source(), Some(&tail.children[0].span));
        assert!(matches!(&children[1], Datum::Symbol(s,None) if s=="y"));
    }
}
