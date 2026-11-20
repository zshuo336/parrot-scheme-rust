use alloc::string::{String, ToString};
use core::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    Reader,
    Compile,
    Verify,
    Syntax,
    Library,
    Unbound,
    Uninitialized,
    Arity,
    Type,
    Assertion,
    Range,
    Numeric,
    Values,
    Uncaught,
    Resource,
    Cancelled,
    Interrupted,
    Unsupported,
    State,
    Io,
    Host,
    HostTimeout,
    Fatal,
}

impl ErrorKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Reader => "reader",
            Self::Compile => "compile",
            Self::Verify => "verify",
            Self::Syntax => "syntax",
            Self::Library => "library",
            Self::Unbound => "unbound",
            Self::Uninitialized => "uninitialized",
            Self::Arity => "arity",
            Self::Type => "type",
            Self::Assertion => "assertion",
            Self::Range => "range",
            Self::Numeric => "numeric",
            Self::Values => "values",
            Self::Uncaught => "uncaught",
            Self::Resource => "resource",
            Self::Cancelled => "cancelled",
            Self::Interrupted => "interrupted",
            Self::Unsupported => "unsupported",
            Self::State => "state",
            Self::Io => "i/o",
            Self::Host => "host",
            Self::HostTimeout => "host-timeout",
            Self::Fatal => "fatal",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Error {
    pub kind: ErrorKind,
    pub message: String,
    pub offset: Option<usize>,
    pub span: Option<alloc::boxed::Box<crate::SourceSpan>>,
    pub incomplete: bool,
    /// 未处理的显式 Scheme 异常，能跨宿主数据边界时保存其数据快照。
    pub raised: Option<alloc::boxed::Box<crate::Datum>>,
    pub condition: Option<alloc::boxed::Box<crate::Root>>,
    pub cause: Option<alloc::sync::Arc<dyn core::error::Error + Send + Sync>>,
    pub suppressed: alloc::vec::Vec<Error>,
}
impl PartialEq for Error {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.message == other.message
            && self.offset == other.offset
            && self.span == other.span
            && self.incomplete == other.incomplete
            && self.raised == other.raised
            && self.condition == other.condition
            && self.suppressed == other.suppressed
            && match (&self.cause, &other.cause) {
                (None, None) => true,
                (Some(a), Some(b)) => alloc::sync::Arc::ptr_eq(a, b),
                _ => false,
            }
    }
}

impl Error {
    pub fn host(cause: impl core::error::Error + Send + Sync + 'static) -> Self {
        let mut error = Self::new(ErrorKind::Host, "Native operation failed");
        error.cause = Some(alloc::sync::Arc::new(cause));
        error
    }
    pub fn new(kind: ErrorKind, message: impl ToString) -> Self {
        Self {
            kind,
            message: message.to_string(),
            offset: None,
            span: None,
            incomplete: false,
            raised: None,
            condition: None,
            cause: None,
            suppressed: alloc::vec::Vec::new(),
        }
    }
    pub(crate) fn at(mut self, offset: usize) -> Self {
        self.offset = Some(offset);
        self
    }
    pub fn with_span(mut self, span: crate::SourceSpan) -> Self {
        self.offset = Some(span.start_byte);
        self.span = Some(alloc::boxed::Box::new(span));
        self
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind.code(), self.message)?;
        if let Some(span) = &self.span {
            write!(f, " ({span})")?;
        } else if let Some(offset) = self.offset {
            write!(f, " (byte {offset})")?;
        }
        Ok(())
    }
}

impl core::error::Error for Error {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        self.cause
            .as_deref()
            .map(|cause| cause as &(dyn core::error::Error + 'static))
    }
}

pub type Result<T> = core::result::Result<T, Error>;
