use crate::{Error, ErrorKind, Limits, Number, Result};
use alloc::{
    borrow::Cow,
    boxed::Box,
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};

/// datum 的源位置树。缩写的合成关键字与其原始符号共享来源。
#[derive(Clone, Debug, PartialEq)]
pub struct LocatedDatum {
    pub value: Datum,
    pub span: crate::SourceSpan,
    pub children: Vec<LocatedDatum>,
}

/// 输入按 Unicode 标量计数；peek 不消费输入，take 恰好消费一个标量。
pub trait DatumInput {
    fn peek(&mut self, ahead: usize) -> Result<Option<char>>;
    fn take(&mut self) -> Result<Option<char>>;
}

/// 增量输入不声明完整内容摘要；与文本 Reader 共用同一词法、语法实现。
pub struct StreamDatumReader<I> {
    input: I,
    name: String,
    buffer: String,
    at: usize,
    nodes: usize,
    limits: Limits,
    cancellation: crate::Cancellation,
}
impl<I: DatumInput> StreamDatumReader<I> {
    pub fn new(
        name: impl Into<String>,
        input: I,
        limits: Limits,
        cancellation: crate::Cancellation,
    ) -> Result<Self> {
        cancellation.check()?;
        Ok(Self {
            input,
            name: name.into(),
            buffer: String::new(),
            at: 0,
            nodes: 0,
            limits,
            cancellation,
        })
    }
    pub fn read_next(&mut self) -> Result<Option<LocatedDatum>> {
        let begin = self.at;
        let mut parser = Reader {
            source: Cow::Owned(core::mem::take(&mut self.buffer)),
            at: self.at,
            nodes: self.nodes,
            limits: &self.limits,
            cancellation: Some(&self.cancellation),
            locations: None,
            source_text: None,
            input: Some(&mut self.input),
            input_error: None,
        };
        let parsed = (|| {
            parser.skip(0)?;
            if parser.peek().is_none() {
                return Ok(None);
            }
            parser.datum(0).map(Some)
        })();
        self.at = parser.at;
        self.nodes = parser.nodes;
        let input_error = parser.input_error.take();
        self.buffer = parser.source.into_owned();
        let span = |offset| {
            let text = crate::SourceText::new(&self.name, self.buffer.as_str());
            let mut span = text.span(offset, offset);
            span.source = None;
            span
        };
        self.cancellation
            .check()
            .map_err(|e| e.with_span(span(self.at)))?;
        if let Some(error) = input_error {
            return Err(error.with_span(span(self.at)));
        }
        let Some(_) = parsed.map_err(|e: Error| {
            let offset = e.offset.unwrap_or(self.at);
            e.with_span(span(offset))
        })?
        else {
            return Ok(None);
        };
        // 只重读本次消费的片段以建立位置树；每个标量最多解析两次，不按字符重新解析。
        let mut reader = DatumReader::with_cancellation(
            &self.name,
            &self.buffer[begin..self.at],
            self.limits.clone(),
            self.cancellation.clone(),
        )?;
        let mut node = reader
            .read_next()?
            .ok_or_else(|| Error::new(ErrorKind::State, "Missing streamed datum"))?;
        let source = crate::SourceText::new(&self.name, &self.buffer[..self.at]);
        fn relocate(node: &mut LocatedDatum, source: &crate::SourceText, begin: usize) {
            let mut span = source.span(begin + node.span.start_byte, begin + node.span.end_byte);
            span.source = None;
            node.span = span;
            for child in &mut node.children {
                relocate(child, source, begin);
            }
        }
        relocate(&mut node, &source, begin);
        Ok(Some(node))
    }
}

pub struct DatumReader {
    source: crate::SourceText,
    at: usize,
    nodes: usize,
    limits: Limits,
    cancellation: crate::Cancellation,
}
impl DatumReader {
    pub fn from_utf8(name: impl Into<String>, bytes: &[u8], limits: Limits) -> Result<Self> {
        Self::from_utf8_with_cancellation(name, bytes, limits, crate::Cancellation::default())
    }
    pub fn from_utf8_with_cancellation(
        name: impl Into<String>,
        bytes: &[u8],
        limits: Limits,
        cancellation: crate::Cancellation,
    ) -> Result<Self> {
        let name = name.into();
        cancellation
            .check()
            .map_err(|e| e.with_span(crate::SourceSpan::synthetic(name.clone(), 0, 0, 1, 1)))?;
        let text = core::str::from_utf8(bytes).map_err(|error| {
            Error::new(ErrorKind::Reader, "Invalid UTF-8 source").with_span(
                crate::SourceSpan::synthetic(
                    name.clone(),
                    error.valid_up_to(),
                    error.valid_up_to(),
                    1,
                    1,
                ),
            )
        })?;
        Self::with_cancellation(name, text, limits, cancellation)
    }
    pub fn new(name: impl Into<String>, text: &str, limits: Limits) -> Result<Self> {
        Self::with_cancellation(name, text, limits, crate::Cancellation::default())
    }
    pub fn with_cancellation(
        name: impl Into<String>,
        text: &str,
        limits: Limits,
        cancellation: crate::Cancellation,
    ) -> Result<Self> {
        let name = name.into();
        cancellation
            .check()
            .map_err(|e| e.with_span(crate::SourceSpan::synthetic(name.clone(), 0, 0, 1, 1)))?;
        if text.len() > limits.source_bytes {
            return Err(Error::new(ErrorKind::Resource, "Source exceeds byte limit"));
        }
        Ok(Self {
            source: crate::SourceText::new(name, text),
            at: 0,
            nodes: 0,
            limits,
            cancellation,
        })
    }
    pub fn source(&self) -> &crate::SourceText {
        &self.source
    }
    pub fn read_next(&mut self) -> Result<Option<LocatedDatum>> {
        self.cancellation.check()?;
        let mut parser = Reader {
            source: Cow::Borrowed(self.source.text()),
            at: self.at,
            nodes: self.nodes,
            limits: &self.limits,
            cancellation: Some(&self.cancellation),
            locations: Some(Vec::new()),
            source_text: Some(&self.source),
            input: None,
            input_error: None,
        };
        let result = (|| {
            parser.skip(0)?;
            if parser.peek().is_none() {
                return Ok(None);
            }
            parser.datum(0)?;
            Ok(parser.locations.as_mut().unwrap().pop())
        })();
        self.at = parser.at;
        self.nodes = parser.nodes;
        self.cancellation.check()?;
        result.map_err(|error: Error| {
            if error.span.is_some() {
                error
            } else {
                let offset = error.offset.unwrap_or(self.at);
                error.with_span(self.source.span(offset, offset))
            }
        })
    }
    pub fn read_all(&mut self) -> Result<Vec<LocatedDatum>> {
        let mut forms = Vec::new();
        while let Some(form) = self.read_next()? {
            forms.push(form);
        }
        Ok(forms)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Datum {
    Unspecified,
    Boolean(bool),
    Number(Number),
    Character(char),
    String(String),
    Symbol(String),
    List(Vec<Datum>, Option<Box<Datum>>),
    Vector(Vec<Datum>),
    Bytevector(Vec<u8>),
}

impl Datum {
    pub fn symbol(name: impl Into<String>) -> Self {
        Self::Symbol(name.into())
    }
    pub fn list(values: Vec<Self>) -> Self {
        Self::List(values, None)
    }
    pub fn write(&self) -> String {
        self.render(false)
    }
    pub fn display(&self) -> String {
        self.render(true)
    }
    pub(crate) fn render(&self, display: bool) -> String {
        match self {
            Self::Unspecified => "#<unspecified>".into(),
            Self::Boolean(b) => if *b { "#t" } else { "#f" }.into(),
            Self::Number(n) => n.write(),
            Self::Character(c) => {
                if display {
                    c.to_string()
                } else {
                    format!("#\\x{:x}", *c as u32)
                }
            }
            Self::String(s) if display => s.clone(),
            Self::String(s) => {
                let mut out = String::from("\"");
                for c in s.chars() {
                    match c {
                        '"' => out.push_str("\\\""),
                        '\\' => out.push_str("\\\\"),
                        '\n' => out.push_str("\\n"),
                        '\r' => out.push_str("\\r"),
                        '\t' => out.push_str("\\t"),
                        c if c.is_control() => out.push_str(&format!("\\x{:x};", c as u32)),
                        c => out.push(c),
                    }
                }
                out.push('"');
                out
            }
            Self::Symbol(s) => {
                let plain = s.chars().next().is_some_and(initial)
                    || matches!(s.as_str(), "+" | "-" | "...")
                    || s.starts_with("->");
                if plain && s.chars().skip(1).all(subsequent) {
                    s.clone()
                } else {
                    s.chars().map(|c| format!("\\x{:x};", c as u32)).collect()
                }
            }
            Self::List(xs, tail) => {
                let mut s = String::from("(");
                let mut elements = xs.as_slice();
                let mut rest = tail.as_deref();
                let mut first = true;
                loop {
                    for x in elements {
                        if !first {
                            s.push(' ');
                        }
                        first = false;
                        s.push_str(&x.render(display));
                    }
                    if let Some(Self::List(xs, tail)) = rest {
                        elements = xs;
                        rest = tail.as_deref();
                    } else {
                        break;
                    }
                }
                if let Some(t) = rest {
                    s.push_str(" . ");
                    s.push_str(&t.render(display));
                }
                s.push(')');
                s
            }
            Self::Vector(xs) => format!("#{}", Self::list(xs.clone()).render(display)),
            Self::Bytevector(xs) => format!(
                "#vu8({})",
                xs.iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
        }
    }
}

fn initial(c: char) -> bool {
    if c as u32 >= 128 {
        return matches!(crate::unicode::category(c), 1..=6 | 10 | 11 | 17 | 19 | 22..=27);
    }
    c.is_ascii_alphabetic()
        || matches!(
            c,
            '!' | '$' | '%' | '&' | '*' | '/' | ':' | '<' | '=' | '>' | '?' | '~' | '_' | '^'
        )
}
fn subsequent(c: char) -> bool {
    initial(c)
        || c.is_ascii_digit()
        || matches!(crate::unicode::category(c), 7..=9)
        || matches!(c, '+' | '-' | '.' | '@')
}
fn delimiter(c: char) -> bool {
    crate::unicode::whitespace(c)
        || matches!(
            c,
            '(' | ')' | '[' | ']' | '"' | ';' | '\'' | '`' | ',' | '#'
        )
}

pub fn read(source: &str, limits: &Limits) -> Result<Vec<Datum>> {
    read_controlled(source, limits, None)
}
pub fn read_with_cancellation(
    source: &str,
    limits: &Limits,
    cancellation: &crate::Cancellation,
) -> Result<Vec<Datum>> {
    read_controlled(source, limits, Some(cancellation))
}
pub(crate) fn read_controlled(
    source: &str,
    limits: &Limits,
    cancellation: Option<&crate::Cancellation>,
) -> Result<Vec<Datum>> {
    if let Some(token) = cancellation {
        token.check()?;
    }
    let result = (|| {
        if source.len() > limits.source_bytes {
            return Err(Error::new(ErrorKind::Resource, "Source exceeds byte limit"));
        }
        let mut reader = Reader {
            source: Cow::Borrowed(source),
            at: 0,
            nodes: 0,
            limits,
            cancellation,
            locations: None,
            source_text: None,
            input: None,
            input_error: None,
        };
        let mut result = Vec::new();
        reader.skip(0)?;
        while reader.peek().is_some() {
            result.push(reader.datum(0)?);
            reader.skip(0)?;
        }
        Ok(result)
    })();
    if let Some(token) = cancellation {
        token.check()?;
    }
    result
}

/// 返回单个 datum 及其消耗的 UTF-8 字节数，不吞掉 datum 后的空白。
pub(crate) fn read_one(source: &str, limits: &Limits) -> Result<(Option<Datum>, usize)> {
    if source.len() > limits.source_bytes {
        return Err(Error::new(ErrorKind::Resource, "Source exceeds byte limit"));
    }
    let mut reader = Reader {
        source: Cow::Borrowed(source),
        at: 0,
        nodes: 0,
        limits,
        cancellation: None,
        locations: None,
        source_text: None,
        input: None,
        input_error: None,
    };
    reader.skip(0)?;
    let datum = if reader.peek().is_some() {
        Some(reader.datum(0)?)
    } else {
        None
    };
    Ok((datum, reader.at))
}

struct Reader<'a> {
    source: Cow<'a, str>,
    at: usize,
    nodes: usize,
    limits: &'a Limits,
    cancellation: Option<&'a crate::Cancellation>,
    locations: Option<Vec<LocatedDatum>>,
    source_text: Option<&'a crate::SourceText>,
    input: Option<&'a mut dyn DatumInput>,
    input_error: Option<Error>,
}
enum Compound {
    Sequence {
        close: char,
        kind: u8,
        values: Vec<Datum>,
        tail: Option<Box<Datum>>,
        dotted: u8,
    },
    Abbreviation(&'static str),
}
struct ReadFrame {
    start: usize,
    head_end: usize,
    form: Compound,
    children: Vec<LocatedDatum>,
}
impl Reader<'_> {
    fn ensure(&mut self, count: usize) {
        if self.input_error.is_some()
            || self
                .cancellation
                .is_some_and(crate::Cancellation::is_cancelled)
        {
            return;
        }
        let Some(input) = &mut self.input else {
            return;
        };
        let mut buffered = self.source[self.at..].chars().count();
        while buffered < count {
            match input.peek(buffered) {
                Ok(Some(c)) => {
                    if self.source.len().saturating_add(c.len_utf8()) > self.limits.source_bytes {
                        self.input_error =
                            Some(Error::new(ErrorKind::Resource, "Source exceeds byte limit"));
                        break;
                    }
                    self.source.to_mut().push(c);
                    buffered += 1;
                }
                Ok(None) => break,
                Err(error) => {
                    self.input_error = Some(error);
                    break;
                }
            }
        }
    }
    fn peek(&mut self) -> Option<char> {
        self.ensure(1);
        if self
            .cancellation
            .is_some_and(crate::Cancellation::is_cancelled)
        {
            return None;
        }
        if self.input_error.is_some() {
            None
        } else {
            self.source[self.at..].chars().next()
        }
    }
    fn take(&mut self) -> Option<char> {
        let c = self.peek()?;
        if let Some(input) = &mut self.input {
            match input.take() {
                Ok(Some(actual)) if actual == c => {}
                Ok(_) => {
                    self.input_error = Some(Error::new(
                        ErrorKind::Reader,
                        "Input changed between peek and take",
                    ));
                    return None;
                }
                Err(error) => {
                    self.input_error = Some(error);
                    return None;
                }
            }
        }
        self.at += c.len_utf8();
        Some(c)
    }
    fn starts(&mut self, s: &str) -> bool {
        self.ensure(s.chars().count());
        !self
            .cancellation
            .is_some_and(crate::Cancellation::is_cancelled)
            && self.input_error.is_none()
            && self.source[self.at..].starts_with(s)
    }
    fn after(&mut self, ascii_bytes: usize) -> Option<char> {
        self.ensure(ascii_bytes + 1);
        self.source.get(self.at + ascii_bytes..)?.chars().next()
    }
    fn advance(&mut self, bytes: usize) {
        let end = self.at + bytes;
        while self.at < end && self.take().is_some() {}
    }
    fn error(&self, message: &str) -> Error {
        Error::new(ErrorKind::Reader, message).at(self.at)
    }
    fn incomplete(&self, message: &str) -> Error {
        let mut error = self.error(message);
        error.incomplete = true;
        error
    }
    fn depth(&self, depth: usize) -> Result<()> {
        if depth > self.limits.syntax_depth {
            Err(Error::new(ErrorKind::Resource, "Datum nesting limit exceeded").at(self.at))
        } else {
            Ok(())
        }
    }
    fn skip(&mut self, depth: usize) -> Result<()> {
        self.depth(depth)?;
        loop {
            while self.peek().is_some_and(crate::unicode::whitespace) {
                self.take();
            }
            if self.starts(";") {
                while self
                    .take()
                    .is_some_and(|c| !matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}'))
                {
                }
            } else if self.starts("#|") {
                self.advance(2);
                let mut nesting = 1;
                while nesting > 0 {
                    if self.starts("#|") {
                        nesting += 1;
                        self.depth(depth + nesting)?;
                        self.advance(2);
                    } else if self.starts("|#") {
                        nesting -= 1;
                        self.advance(2);
                    } else if self.take().is_none() {
                        return Err(self.incomplete("Unclosed block comment"));
                    }
                }
            } else if self.starts("#;") {
                self.advance(2);
                let retained = self.locations.as_ref().map_or(0, Vec::len);
                self.datum(depth + 1)?;
                if let Some(nodes) = &mut self.locations {
                    nodes.truncate(retained);
                }
            } else if self.starts("#!r6rs") && self.after(6).is_none_or(delimiter) {
                self.advance(6);
            } else {
                break;
            }
        }
        Ok(())
    }
    fn datum(&mut self, depth: usize) -> Result<Datum> {
        let mut stack: Vec<ReadFrame> = Vec::new();
        loop {
            self.depth(depth + stack.len())?;
            self.skip(depth + stack.len())?;
            let start = self.at;
            let c = self
                .peek()
                .ok_or_else(|| self.incomplete("Expected datum"))?;
            let mut completed = None;
            if matches!(c, ')' | ']') {
                let Some(frame) = stack.pop() else {
                    return Err(self.error("Unexpected closing bracket"));
                };
                let Compound::Sequence {
                    close,
                    kind,
                    values,
                    tail,
                    dotted,
                } = frame.form
                else {
                    return Err(self.error("Expected datum before closing bracket"));
                };
                if c != close {
                    return Err(self.error("Mismatched brackets"));
                }
                if dotted == 1 {
                    return Err(self.error("Expected dotted tail"));
                }
                self.take();
                let value = match kind {
                    0 => Datum::List(values, tail),
                    1 => Datum::Vector(values),
                    _ => {
                        let mut bytes = Vec::with_capacity(values.len());
                        for value in values {
                            let Datum::Number(n) = value else {
                                return Err(self.error("Bytevector requires exact octets"));
                            };
                            bytes.push(
                                n.as_index(255)
                                    .map_err(|_| self.error("Bytevector requires exact octets"))?
                                    as u8,
                            );
                        }
                        Datum::Bytevector(bytes)
                    }
                };
                completed = Some((frame.start, value, frame.children));
            } else {
                if let Some(ReadFrame {
                    form:
                        Compound::Sequence {
                            values,
                            kind,
                            dotted,
                            ..
                        },
                    ..
                }) = stack.last_mut()
                {
                    if *dotted == 2 {
                        return Err(self.error("Expected closing bracket after dotted tail"));
                    }
                    if c == '.' && self.after(1).is_none_or(delimiter) {
                        if *kind != 0 || values.is_empty() || *dotted != 0 {
                            return Err(self.error("Invalid dotted tail"));
                        }
                        *dotted = 1;
                        self.take();
                        continue;
                    }
                }
                self.nodes += 1;
                if self.nodes > self.limits.syntax_nodes {
                    return Err(Error::new(
                        ErrorKind::Resource,
                        "Syntax node limit exceeded",
                    ));
                }
                let sequence = match c {
                    '(' => Some((')', 0, 1)),
                    '[' => Some((']', 0, 1)),
                    '#' if self.starts("#(") => Some((')', 1, 2)),
                    '#' if self.starts("#vu8(") => Some((')', 2, 5)),
                    _ => None,
                };
                if let Some((close, kind, length)) = sequence {
                    self.advance(length);
                    stack.push(ReadFrame {
                        start,
                        head_end: self.at,
                        form: Compound::Sequence {
                            close,
                            kind,
                            values: Vec::new(),
                            tail: None,
                            dotted: 0,
                        },
                        children: Vec::new(),
                    });
                    continue;
                }
                let syntax = c == '#' && matches!(self.after(1), Some('\'' | '`' | ','));
                let abbreviation = if syntax {
                    self.after(1)
                } else if matches!(c, '\'' | '`' | ',') {
                    Some(c)
                } else {
                    None
                };
                if let Some(mark) = abbreviation {
                    self.advance(if syntax { 2 } else { 1 });
                    let splice = mark == ',' && self.starts("@");
                    if splice {
                        self.advance(1);
                    }
                    let name = match (syntax, mark, splice) {
                        (false, '\'', _) => "quote",
                        (false, '`', _) => "quasiquote",
                        (false, _, false) => "unquote",
                        (false, _, true) => "unquote-splicing",
                        (true, '\'', _) => "syntax",
                        (true, '`', _) => "quasisyntax",
                        (true, _, false) => "unsyntax",
                        (true, _, true) => "unsyntax-splicing",
                    };
                    stack.push(ReadFrame {
                        start,
                        head_end: self.at,
                        form: Compound::Abbreviation(name),
                        children: Vec::new(),
                    });
                    continue;
                }
            }
            let (mut start, mut value, children) = match completed {
                Some(value) => value,
                None => (start, self.scalar()?, Vec::new()),
            };
            let mut node = self.source_text.map(|source| LocatedDatum {
                value: value.clone(),
                span: source.span(start, self.at),
                children,
            });
            loop {
                let Some(frame) = stack.last_mut() else {
                    if let (Some(locations), Some(node)) = (&mut self.locations, node) {
                        locations.push(node);
                    }
                    return Ok(value);
                };
                match &mut frame.form {
                    Compound::Sequence {
                        values,
                        tail,
                        dotted,
                        ..
                    } => {
                        if *dotted == 1 {
                            *tail = Some(Box::new(value));
                            *dotted = 2;
                        } else {
                            values.push(value);
                        }
                        if let Some(node) = node {
                            frame.children.push(node);
                        }
                        break;
                    }
                    Compound::Abbreviation(_) => {
                        let frame = stack.pop().unwrap();
                        let Compound::Abbreviation(name) = frame.form else {
                            unreachable!()
                        };
                        value = Datum::list(vec![Datum::symbol(name), value]);
                        start = frame.start;
                        node = self.source_text.map(|source| {
                            let keyword = LocatedDatum {
                                value: Datum::symbol(name),
                                span: source.span(start, frame.head_end),
                                children: Vec::new(),
                            };
                            LocatedDatum {
                                value: value.clone(),
                                span: source.span(start, self.at),
                                children: vec![keyword, node.unwrap()],
                            }
                        });
                    }
                }
            }
        }
    }
    fn scalar(&mut self) -> Result<Datum> {
        let c = self
            .take()
            .ok_or_else(|| self.incomplete("Expected datum"))?;
        match c {
            '"' => Ok(Datum::String(self.string()?)),
            '#' if self.starts("\\") => {
                self.advance(1);
                Ok(Datum::Character(self.character()?))
            }
            _ => {
                let token = self.token(c)?;
                if token.eq_ignore_ascii_case("#t") {
                    return Ok(Datum::Boolean(true));
                }
                if token.eq_ignore_ascii_case("#f") {
                    return Ok(Datum::Boolean(false));
                }
                if let Some(n) = Number::parse(&token, self.limits.number_bits)? {
                    return Ok(Datum::Number(n));
                }
                Ok(Datum::Symbol(self.identifier(&token)?))
            }
        }
    }
    fn hex(&mut self, terminated: bool) -> Result<char> {
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
            self.take();
        }
        if start == self.at {
            return Err(self.error("Expected Unicode scalar hex digits"));
        }
        let n = u32::from_str_radix(&self.source[start..self.at], 16)
            .map_err(|_| self.error("Invalid Unicode scalar"))?;
        if terminated && self.take() != Some(';') {
            return Err(self.error("Expected semicolon after hex escape"));
        }
        char::from_u32(n).ok_or_else(|| self.error("Invalid Unicode scalar"))
    }
    fn string(&mut self) -> Result<String> {
        let mut out = String::new();
        loop {
            match self
                .take()
                .ok_or_else(|| self.incomplete("Unclosed string"))?
            {
                '"' => return Ok(out),
                '\\' => {
                    let c = self
                        .take()
                        .ok_or_else(|| self.incomplete("Unclosed escape"))?;
                    match c {
                        'a' => out.push('\u{7}'),
                        'b' => out.push('\u{8}'),
                        't' => out.push('\t'),
                        'n' => out.push('\n'),
                        'v' => out.push('\u{b}'),
                        'f' => out.push('\u{c}'),
                        'r' => out.push('\r'),
                        '"' | '\\' => out.push(c),
                        'x' => {
                            let h = self.hex(true)?;
                            out.push(h);
                        }
                        c if c.is_whitespace() => {
                            let mut newline = matches!(c, '\r' | '\n' | '\u{85}' | '\u{2028}');
                            while self.peek().is_some_and(char::is_whitespace) {
                                newline |= matches!(
                                    self.take(),
                                    Some('\r' | '\n' | '\u{85}' | '\u{2028}')
                                );
                            }
                            if !newline {
                                return Err(self.error("String continuation requires newline"));
                            }
                        }
                        _ => return Err(self.error("Invalid string escape")),
                    }
                }
                '\r' => {
                    if self.starts("\n") || self.starts("\u{85}") {
                        self.take();
                    }
                    out.push('\n');
                }
                '\u{85}' | '\u{2028}' => out.push('\n'),
                c => out.push(c),
            }
            if out.len() > self.limits.source_bytes {
                return Err(Error::new(
                    ErrorKind::Resource,
                    "String size limit exceeded",
                ));
            }
        }
    }
    fn token(&mut self, first: char) -> Result<String> {
        let mut out = first.to_string();
        loop {
            if out.ends_with('\\') {
                if self.take() != Some('x') {
                    return Err(self.error("Expected identifier hex escape"));
                }
                out.push('x');
                let start = self.at;
                self.hex(true)?;
                out.push_str(&self.source[start..self.at]);
            }
            match self.peek() {
                Some(c) if !delimiter(c) || c == '#' && out.starts_with('#') => {
                    out.push(c);
                    self.take();
                }
                _ => break,
            }
            if out.len() > 65536 {
                return Err(Error::new(
                    ErrorKind::Resource,
                    "Token exceeds length limit",
                ));
            }
        }
        Ok(out)
    }
    fn identifier(&self, token: &str) -> Result<String> {
        if matches!(token, "+" | "-" | "...") {
            return Ok(token.into());
        }
        let mut chars = token.chars().peekable();
        let mut result = String::new();
        let mut i = 0;
        while let Some(c) = chars.next() {
            if c == '\\' {
                if chars.next() != Some('x') {
                    return Err(self.error("Invalid identifier escape"));
                }
                let mut h = String::new();
                for c in chars.by_ref() {
                    if c == ';' {
                        break;
                    }
                    h.push(c);
                }
                let c = u32::from_str_radix(&h, 16)
                    .ok()
                    .and_then(char::from_u32)
                    .ok_or_else(|| self.error("Invalid identifier escape"))?;
                result.push(c);
            } else {
                if !(if i == 0 {
                    initial(c) || token.starts_with("->")
                } else {
                    subsequent(c)
                }) {
                    return Err(self.error("Invalid R6RS identifier"));
                }
                result.push(c);
            }
            i += 1;
        }
        if result.is_empty() {
            return Err(self.error("Empty identifier"));
        }
        Ok(result)
    }
    fn character(&mut self) -> Result<char> {
        let first = self
            .take()
            .ok_or_else(|| self.incomplete("Expected character"))?;
        let mut text = first.to_string();
        while self.peek().is_some_and(|c| !delimiter(c)) {
            text.push(self.take().unwrap());
        }
        if text.chars().count() == 1 {
            return Ok(first);
        }
        let value = match text.as_str() {
            "nul" => '\0',
            "alarm" => '\u{7}',
            "backspace" => '\u{8}',
            "tab" => '\t',
            "linefeed" | "newline" => '\n',
            "vtab" => '\u{b}',
            "page" => '\u{c}',
            "return" => '\r',
            "esc" => '\u{1b}',
            "space" => ' ',
            "delete" => '\u{7f}',
            s if s.starts_with('x') => u32::from_str_radix(&s[1..], 16)
                .ok()
                .and_then(char::from_u32)
                .ok_or_else(|| self.error("Invalid character scalar"))?,
            _ => return Err(self.error("Unknown character name")),
        };
        Ok(value)
    }
}
