use super::{Compound, Datum, Elements, LocatedDatum, ReadFrame, Reader};

const START_WIDTH: usize = 128;
const SCAN_BYTES: usize = 256;

/// Counts simple, flat tokens ahead of the text reader. Each attached element
/// permits one bounded scan without consuming input, budget or a parser step.
pub(super) struct SequenceHint {
    frame_start: usize,
    cursor: usize,
    total: usize,
    in_token: bool,
}

impl SequenceHint {
    pub(super) fn on_element(
        active: &mut Option<Self>,
        reader: &Reader<'_>,
        frame: &mut ReadFrame,
    ) {
        let Compound::Sequence {
            close,
            values: Elements::List(values) | Elements::Vector(values),
            dotted: 0,
            ..
        } = &mut frame.form
        else {
            *active = None;
            return;
        };
        if values.len() == START_WIDTH
            && reader.input.is_none()
            && reader.source.len().saturating_sub(reader.at) >= 4096
        {
            *active = Some(Self {
                frame_start: frame.start,
                cursor: reader.at,
                total: START_WIDTH,
                in_token: false,
            });
        }
        let Some(hint) = active.as_mut() else { return };
        if frame.start != hint.frame_start || hint.cursor < reader.at {
            *active = None;
            return;
        }
        let bytes = reader.source.as_bytes();
        let end = hint.cursor.saturating_add(SCAN_BYTES).min(bytes.len());
        for &byte in &bytes[hint.cursor..end] {
            if byte == *close as u8 {
                let additional = hint.total.saturating_sub(values.len());
                let located = !frame.children.is_empty();
                if additional > 0
                    && Self::fits(reader, additional, located)
                    && values.try_reserve_exact(additional).is_ok()
                    && located
                {
                    let _ = frame.children.try_reserve_exact(additional);
                }
                *active = None;
                return;
            }
            if byte.is_ascii_whitespace() {
                hint.in_token = false;
            } else if byte.is_ascii_alphanumeric() || b"#$%&*+-/:<=>?@^_~".contains(&byte) {
                if !hint.in_token {
                    hint.total += 1;
                    hint.in_token = true;
                }
            } else {
                // Delimited literals, dotted tails, directives and nested forms use normal growth.
                *active = None;
                return;
            }
        }
        hint.cursor = end;
        if end == bytes.len()
            || hint.total.saturating_sub(values.len())
                > reader.limits.syntax_nodes.saturating_sub(reader.nodes)
        {
            *active = None;
        }
    }

    fn fits(reader: &Reader<'_>, additional: usize, located: bool) -> bool {
        let element = core::mem::size_of::<Datum>()
            + if located {
                core::mem::size_of::<LocatedDatum>()
            } else {
                0
            };
        let charged = reader
            .budget
            .map_or(0, |budget| budget.usage().allocation_bytes);
        additional <= reader.limits.syntax_nodes.saturating_sub(reader.nodes)
            && additional.saturating_mul(element) as u64
                <= reader
                    .limits
                    .resources
                    .allocation_bytes
                    .saturating_sub(charged)
    }
}
