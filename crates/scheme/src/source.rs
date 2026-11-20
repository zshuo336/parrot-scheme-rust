use alloc::{format, string::String, sync::Arc, vec::Vec};
use core::fmt;
use sha2::{Digest, Sha256};

/// 名称与原始 UTF-8 内容共同确定版本；CRLF 和注释均参与摘要。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SourceIdentity {
    pub name: String,
    pub sha256: String,
    pub utf8_bytes: usize,
}
impl SourceIdentity {
    pub fn text(name: impl Into<String>, text: &str) -> Self {
        let digest = Sha256::digest(text.as_bytes());
        Self {
            name: name.into(),
            sha256: digest.iter().map(|b| format!("{b:02x}")).collect(),
            utf8_bytes: text.len(),
        }
    }
}
impl fmt::Display for SourceIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}@{} ({} bytes)",
            self.name, self.sha256, self.utf8_bytes
        )
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceSpan {
    pub name: String,
    pub source: Option<Arc<SourceIdentity>>,
    pub start_byte: usize,
    pub end_byte: usize,
    pub line: usize,
    pub column: usize,
}
impl SourceSpan {
    pub fn synthetic(
        name: impl Into<String>,
        start_byte: usize,
        end_byte: usize,
        line: usize,
        column: usize,
    ) -> Self {
        Self {
            name: name.into(),
            source: None,
            start_byte,
            end_byte,
            line,
            column,
        }
    }
}
impl fmt::Display for SourceSpan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.name, self.line, self.column)
    }
}
#[derive(Clone)]
pub struct SourceText {
    identity: Arc<SourceIdentity>,
    text: Arc<str>,
    lines: Arc<Vec<usize>>,
}
impl SourceText {
    pub fn new(name: impl Into<String>, text: impl Into<Arc<str>>) -> Self {
        let text = text.into();
        let identity = Arc::new(SourceIdentity::text(name, &text));
        let mut lines = alloc::vec![0];
        let mut chars = text.char_indices().peekable();
        while let Some((offset, c)) = chars.next() {
            if c == '\r' {
                let mut end = offset + 1;
                if let Some(&(next, '\n' | '\u{85}')) = chars.peek() {
                    let (_, c) = chars.next().unwrap();
                    end = next + c.len_utf8();
                }
                lines.push(end);
            } else if matches!(c, '\n' | '\u{85}' | '\u{2028}' | '\u{2029}') {
                lines.push(offset + c.len_utf8());
            }
        }
        Self {
            identity,
            text,
            lines: Arc::new(lines),
        }
    }
    pub fn identity(&self) -> &Arc<SourceIdentity> {
        &self.identity
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn span(&self, start: usize, end: usize) -> SourceSpan {
        let mut start = start.min(self.text.len());
        let mut end = end.min(self.text.len());
        while !self.text.is_char_boundary(start) {
            start -= 1;
        }
        while !self.text.is_char_boundary(end) {
            end -= 1;
        }
        let line = self
            .lines
            .partition_point(|offset| *offset <= start)
            .saturating_sub(1);
        SourceSpan {
            name: self.identity.name.clone(),
            source: Some(self.identity.clone()),
            start_byte: start,
            end_byte: end.max(start),
            line: line + 1,
            column: self.text[self.lines[line]..start].chars().count() + 1,
        }
    }
}
