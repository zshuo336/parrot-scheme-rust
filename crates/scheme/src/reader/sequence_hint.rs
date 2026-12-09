use super::{Compound, Datum, Elements, LocatedDatum, ReadFrame, Reader};

use alloc::{boxed::Box, vec::Vec};
use fallible_collections::FallibleBox;

const START_WIDTH: usize = 128;
const SCAN_BYTES: usize = 256;

#[derive(Clone, Copy, Eq, PartialEq)]
enum Token {
    Between,
    Atom,
    String,
    Escape,
    LineComment,
    DatumComment,
    Character { remaining: u8 },
    CharacterName,
    BlockComment { depth: u16, previous: u8 },
}

/// Counts simple tokens and parenthesized lists ahead of the reader. Each outer element
/// permits one bounded scan without consuming input, budget or a parser step.
pub(super) struct SequenceHint {
    frame_start: usize,
    cursor: usize,
    total: usize,
    list_depth: usize,
    compound: bool,
    discards: usize,
    token: Token,
}

enum Scan {
    More,
    Complete,
    Unsupported,
}

impl SequenceHint {
    pub(super) fn on_element(
        active: &mut Option<Self>,
        moving: &mut Option<Box<PrefixMove>>,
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
        if let Some(hint) = active.as_ref() {
            if hint.frame_start < frame.start {
                return;
            }
        } else if values.len() != START_WIDTH {
            return;
        }
        if values.len() == START_WIDTH
            && reader.input.is_none()
            && reader.source.len().saturating_sub(reader.at) >= 4096
        {
            *active = Some(Self {
                frame_start: frame.start,
                cursor: reader.at,
                total: START_WIDTH,
                list_depth: 0,
                discards: 0,
                compound: matches!(values.last(), Some(Datum::List(..))),
                token: Token::Between,
            });
        }
        let Some(hint) = active.as_mut() else { return };
        if frame.start != hint.frame_start || hint.cursor < reader.at {
            *active = None;
            return;
        }
        let bytes = reader.source.as_bytes();
        let end = hint.cursor.saturating_add(SCAN_BYTES).min(bytes.len());
        let scanned = if hint.compound {
            hint.scan::<true>(&reader.source, end, *close as u8)
        } else {
            hint.scan::<false>(&reader.source, end, *close as u8)
        };
        match scanned {
            Scan::Complete => {
                let additional = hint.total.saturating_sub(values.len());
                let located = !frame.children.is_empty();
                if additional > 0 && Self::fits(reader, additional, located) {
                    let prefix_bytes = core::mem::size_of_val(values.as_slice())
                        .saturating_add(core::mem::size_of_val(frame.children.as_slice()));
                    if prefix_bytes >= INLINE_COPY_BYTES && hint.total > values.capacity() {
                        *moving = PrefixMove::start(values, &mut frame.children, hint.total);
                    } else if values.try_reserve_exact(additional).is_ok() && located {
                        let _ = frame.children.try_reserve_exact(additional);
                    }
                }
                *active = None;
                return;
            }
            Scan::Unsupported => {
                *active = None;
                return;
            }
            Scan::More => {}
        }
        hint.cursor = end;
        if end == bytes.len()
            || hint.total.saturating_sub(values.len())
                > reader.limits.syntax_nodes.saturating_sub(reader.nodes)
        {
            *active = None;
        }
    }

    fn start_element<const COMPOUND: bool>(&mut self) {
        if COMPOUND && self.list_depth != 0 {
            return;
        }
        if COMPOUND && self.discards != 0 {
            self.discards -= 1;
        } else {
            self.total += 1;
        }
    }

    fn scan<const LISTS: bool>(&mut self, source: &str, end: usize, close: u8) -> Scan {
        let bytes = source.as_bytes();
        for index in self.cursor..end {
            let byte = bytes[index];
            if self.token == Token::CharacterName {
                // 命名字符和十六进制码点的后缀均为 ASCII 字母或数字。
                if byte.is_ascii_alphanumeric() {
                    continue;
                }
                self.token = Token::Between;
            }
            match self.token {
                Token::Character { remaining } => {
                    self.token = if remaining == 1 {
                        Token::CharacterName
                    } else {
                        Token::Character {
                            remaining: remaining - 1,
                        }
                    };
                    continue;
                }
                Token::LineComment => {
                    // A multibyte line ending may straddle two scan windows.
                    let ended = match byte {
                        b'\r' | b'\n' => true,
                        0x85 | 0xa8 | 0xa9 => source
                            .get(..=index)
                            .and_then(|prefix| prefix.chars().next_back())
                            .is_some_and(super::line_comment_ending),
                        _ => false,
                    };
                    if ended {
                        self.token = Token::Between;
                    }
                    continue;
                }
                Token::BlockComment { depth, previous } => {
                    // Delimiters consume two bytes. Keep the previous unmatched byte
                    // when a nested opener or closer crosses a scan boundary.
                    self.token = match (previous, byte) {
                        (b'#', b'|') => {
                            let Some(depth) = depth.checked_add(1) else {
                                return Scan::Unsupported;
                            };
                            Token::BlockComment { depth, previous: 0 }
                        }
                        (b'|', b'#') if depth == 1 => Token::Between,
                        (b'|', b'#') => Token::BlockComment {
                            depth: depth - 1,
                            previous: 0,
                        },
                        _ => Token::BlockComment {
                            depth,
                            previous: byte,
                        },
                    };
                    continue;
                }
                Token::DatumComment => {
                    debug_assert_eq!(byte, b';');
                    self.token = Token::Between;
                    continue;
                }
                Token::Between | Token::Atom
                    if byte == b'#' && bytes.get(index + 1) == Some(&b'\\') =>
                {
                    let Some(first) = source[index + 2..].chars().next() else {
                        return Scan::Unsupported;
                    };
                    self.start_element::<LISTS>();
                    // 首个标量即使是引号、分号或右括号，也属于字符正文。
                    self.token = Token::Character {
                        remaining: 1 + first.len_utf8() as u8,
                    };
                    continue;
                }
                Token::Between if byte == b'#' && bytes.get(index + 1) == Some(&b';') => {
                    if !LISTS {
                        // 后面的 datum 可以是列表；至多一次切换，不重扫窗口前缀。
                        self.compound = true;
                        self.cursor = index;
                        return self.scan::<true>(source, end, close);
                    }
                    if self.list_depth == 0 {
                        self.discards += 1;
                    }
                    self.token = Token::DatumComment;
                    continue;
                }
                Token::Between if byte == b'#' && bytes.get(index + 1) == Some(&b'|') => {
                    self.token = Token::BlockComment {
                        depth: 0,
                        previous: b'#',
                    };
                    continue;
                }
                Token::Escape => {
                    self.token = Token::String;
                    continue;
                }
                Token::String => {
                    self.token = match byte {
                        b'\\' => Token::Escape,
                        b'"' => Token::Between,
                        _ => Token::String,
                    };
                    continue;
                }
                Token::Between if byte == b'"' => {
                    self.start_element::<LISTS>();
                    self.token = Token::String;
                    continue;
                }
                _ if byte == b';' => {
                    if index != 0 && bytes[index - 1] == b'#' {
                        return Scan::Unsupported;
                    }
                    self.token = Token::LineComment;
                    continue;
                }
                _ => {}
            }
            if LISTS && byte == b'(' && self.token == Token::Between {
                self.start_element::<LISTS>();
                self.list_depth += 1;
                continue;
            }
            if LISTS && byte == b')' && self.list_depth != 0 {
                self.list_depth -= 1;
                self.token = Token::Between;
                continue;
            }
            if byte == close && (!LISTS || self.list_depth == 0) {
                return if self.discards == 0 {
                    Scan::Complete
                } else {
                    Scan::Unsupported
                };
            }
            if byte.is_ascii_whitespace() {
                self.token = Token::Between;
            } else if byte.is_ascii_alphanumeric() || b"#$%&*+-/:<=>?@^_~".contains(&byte) {
                if self.token == Token::Between {
                    self.start_element::<LISTS>();
                    self.token = Token::Atom;
                }
            } else {
                // Dotted tails, directives and unsupported delimiters use normal growth.
                return Scan::Unsupported;
            }
        }
        Scan::More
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

const INLINE_COPY_BYTES: usize = 64 * 1024;
const ITEMS_PER_STEP: usize = 8;

pub(super) struct PrefixMove {
    values: alloc::vec::IntoIter<Datum>,
    children: alloc::vec::IntoIter<LocatedDatum>,
}

impl PrefixMove {
    /// A streamed sequence has no closing-delimiter estimate. Wait for a real
    /// next element before allocating room for it, then move the full buffers
    /// through the ordinary cancellable transfer.
    pub(super) fn for_stream_element(
        reader: &Reader<'_>,
        frame: &mut ReadFrame,
    ) -> Option<Box<Self>> {
        let Compound::Sequence {
            values: Elements::List(values) | Elements::Vector(values),
            dotted: 0,
            ..
        } = &mut frame.form
        else {
            return None;
        };
        let len = values.len();
        if len == 0 || len != values.capacity() {
            return None;
        }
        let prefix_bytes = core::mem::size_of_val(values.as_slice())
            .saturating_add(core::mem::size_of_val(frame.children.as_slice()));
        let located = !frame.children.is_empty();
        if prefix_bytes < INLINE_COPY_BYTES || !SequenceHint::fits(reader, len, located) {
            return None;
        }
        Self::start(values, &mut frame.children, len.checked_mul(2)?)
    }

    fn start(
        values: &mut Vec<Datum>,
        children: &mut Vec<LocatedDatum>,
        total: usize,
    ) -> Option<Box<Self>> {
        let mut next_values = Vec::new();
        let mut next_children = Vec::new();
        next_values.try_reserve_exact(total).ok()?;
        if !children.is_empty() {
            next_children.try_reserve_exact(total).ok()?;
        }
        let mut pending = <Box<Self> as FallibleBox<Self>>::try_new(Self {
            values: Vec::new().into_iter(),
            children: Vec::new().into_iter(),
        })
        .ok()?;
        pending.values = core::mem::replace(values, next_values).into_iter();
        pending.children = core::mem::replace(children, next_children).into_iter();
        Some(pending)
    }

    pub(super) fn advance(
        active: &mut Option<Box<Self>>,
        frame: &mut ReadFrame,
        remaining: &mut usize,
    ) {
        let transfer = active.as_mut().expect("active sequence transfer");
        let Compound::Sequence {
            values: Elements::List(values) | Elements::Vector(values),
            ..
        } = &mut frame.form
        else {
            unreachable!("sequence transfer without its frame")
        };
        let count = ITEMS_PER_STEP.min(transfer.values.len());
        values.extend(transfer.values.by_ref().take(count));
        frame
            .children
            .extend(transfer.children.by_ref().take(count));
        *remaining -= 1;
        if transfer.values.len() == 0 {
            debug_assert_eq!(transfer.children.len(), 0);
            *active = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn datum_comments_count_visible_elements_across_scan_boundaries() {
        for (text, expected) in [
            ("#;#f #t)", Some(1)),
            (r"#\)#\; #\λ #\😀 #\xFFFF #\newline)", Some(6)),
            (r##"#\"#\# #\\ #\( #\  #\])"##, Some(6)),
            (r"#;#\space #t #;(#\) #\;) #\x41)", Some(2)),
            (r"atom#\a#\b)", Some(3)),
            (r"#\", None),
            ("#; #; #; a b c d)", Some(1)),
            (r#"#; (a (#; b)) x #; #|#; |# "ü)" y)"#, Some(2)),
            ("#; #; a)", None),
            ("#; '(a) b)", None),
        ] {
            for width in 1..=text.len() {
                let mut hint = SequenceHint {
                    frame_start: 0,
                    cursor: 0,
                    total: 0,
                    list_depth: 0,
                    compound: false,
                    discards: 0,
                    token: Token::Between,
                };
                let result = loop {
                    let end = (hint.cursor + width).min(text.len());
                    let scanned = if hint.compound {
                        hint.scan::<true>(text, end, b')')
                    } else {
                        hint.scan::<false>(text, end, b')')
                    };
                    match scanned {
                        Scan::Complete => break Some(hint.total),
                        Scan::Unsupported => break None,
                        Scan::More => {
                            assert!(end < text.len());
                            hint.cursor = end;
                        }
                    }
                };
                assert_eq!(result, expected, "{text} / {width}");
            }
        }
    }
}
