use crate::{
    Error, ErrorKind, Number, Result,
    heap::{Object, Value},
    primitives::Action,
    vm::{Bundle, Vm},
};
use alloc::{string::String, vec, vec::Vec};

#[derive(Clone, Debug)]
pub(crate) struct Port {
    pub reader_byte: usize,
    pub reader_line: usize,
    pub reader_column: usize,
    pub reader_cr: bool,
    pub file: Option<usize>,
    pub buffer_mode: Option<String>,
    pub data: Vec<u32>,
    pub position: usize,
    pub textual: bool,
    pub input: bool,
    pub output: bool,
    pub closed: bool,
    standard: bool,
    host: Option<usize>,
    transcoder: Option<Value>,
    backing: Option<Value>,
    decoder: crate::codecs::Decoder,
    encoder_first: bool,
    pub exhausted: bool,
    pub custom: Option<Vec<Value>>,
    pub revision: u64,
    ahead: Vec<u32>,
}
impl Port {
    pub fn new(data: Vec<u32>, textual: bool, input: bool, output: bool) -> Self {
        Self {
            reader_byte: 0,
            reader_line: 1,
            reader_column: 1,
            reader_cr: false,
            file: None,
            buffer_mode: None,
            data,
            position: 0,
            textual,
            input,
            output,
            closed: false,
            standard: false,
            host: None,
            transcoder: None,
            backing: None,
            decoder: crate::codecs::Decoder::default(),
            encoder_first: true,
            exhausted: false,
            custom: None,
            revision: 0,
            ahead: Vec::new(),
        }
    }
    pub fn bytes(&self) -> usize {
        (self.data.capacity() + self.ahead.capacity()) * core::mem::size_of::<u32>()
    }
    pub fn roots(&self, out: &mut Vec<Value>) {
        out.extend(self.transcoder.iter().cloned());
        out.extend(self.backing.iter().cloned());
        if let Some(handlers) = &self.custom {
            out.extend_from_slice(handlers);
        }
    }
}
pub(crate) const NAMES: &[&str] = &[
    "port?",
    "input-port?",
    "output-port?",
    "textual-port?",
    "binary-port?",
    "port-eof?",
    "eof-object",
    "eof-object?",
    "current-input-port",
    "current-output-port",
    "current-error-port",
    "standard-input-port",
    "standard-output-port",
    "standard-error-port",
    "close-port",
    "close-input-port",
    "close-output-port",
    "port-has-port-position?",
    "port-has-set-port-position!?",
    "port-position",
    "set-port-position!",
    "open-string-input-port",
    "open-bytevector-input-port",
    "get-char",
    "lookahead-char",
    "read-char",
    "peek-char",
    "get-u8",
    "lookahead-u8",
    "get-string-n",
    "get-string-n!",
    "get-string-all",
    "get-line",
    "get-datum",
    "read",
    "get-bytevector-n",
    "get-bytevector-n!",
    "get-bytevector-some",
    "get-bytevector-all",
    "put-char",
    "put-string",
    "put-datum",
    "put-u8",
    "put-bytevector",
    "flush-output-port",
    "output-port-buffer-mode",
    "buffer-mode?",
    "transcoded-port",
    "port-transcoder",
];
pub(crate) const INTERNAL: &[&str] = &[
    "%file-buffer-mode!",
    "%open-output-port",
    "%extract-output-port",
    "%transcoded-encode",
    "%transcoded-owner",
    "%transcoded-token",
    "%transcoded-check",
    "%transcoded-read-state",
    "%transcoded-byte",
    "%port-look",
    "%port-read-atom",
    "%port-read-failure",
    "%port-sequence",
    "%port-account",
    "%port-depth",
    "%port-token-size",
];
fn fail(message: &str) -> Error {
    Error::new(ErrorKind::Assertion, message)
}
fn arity(a: &[Value], min: usize, max: usize) -> Result<()> {
    if a.len() < min || a.len() > max {
        Err(Error::new(ErrorKind::Arity, "Port argument count mismatch"))
    } else {
        Ok(())
    }
}
pub(crate) fn port(vm: &Vm, value: &Value) -> Result<Port> {
    match vm.heap.get(value) {
        Ok(Object::Port(p)) => Ok(p.clone()),
        _ => Err(fail("Expected port")),
    }
}
fn check(p: &Port, input: bool, textual: bool) -> Result<()> {
    if p.closed || p.textual != textual || if input { !p.input } else { !p.output } {
        Err(fail("Closed port, wrong direction or port kind"))
    } else {
        Ok(())
    }
}
fn integer(vm: &Vm, v: &Value, max: usize) -> Result<usize> {
    vm.number(v)?
        .as_index(max)
        .map_err(|_| fail("Invalid port index"))
}
fn string(vm: &Vm, v: &Value) -> Result<Vec<char>> {
    match vm.heap.get(v) {
        Ok(Object::String(s, _)) => Ok(s.clone()),
        _ => Err(fail("Expected string")),
    }
}
fn bv(vm: &Vm, v: &Value) -> Result<Vec<u8>> {
    match vm.heap.get(v) {
        Ok(Object::Bytevector(s, _)) => Ok(s.clone()),
        _ => Err(fail("Expected bytevector")),
    }
}
fn character(v: &Value) -> Result<char> {
    if let Value::Character(c) = v {
        Ok(*c)
    } else {
        Err(fail("Expected character"))
    }
}
fn number(vm: &mut Vm, n: usize) -> Result<Value> {
    vm.num(Number::Exact(num_rational::BigRational::from_integer(
        n.into(),
    )))
}
fn ret(v: Value) -> Result<Action> {
    Ok(Action::Return(vec![v]))
}
pub(crate) fn result_data(vm: &mut Vm, data: &[u32], textual: bool) -> Result<Value> {
    if textual {
        vm.heap.alloc(Object::String(
            data.iter()
                .map(|c| char::from_u32(*c).expect("port scalar"))
                .collect(),
            true,
        ))
    } else {
        vm.heap.alloc(Object::Bytevector(
            data.iter().map(|c| *c as u8).collect(),
            true,
        ))
    }
}
pub(crate) fn reset(vm: &mut Vm) -> Result<()> {
    let mut ports = Vec::new();
    for i in 0..3 {
        let raw = standard(vm, i)?;
        let tx = vm.native_transcoder.clone();
        let textual = transcode(vm, &raw, &tx)?;
        ports.push(textual);
    }
    vm.current_ports = ports;
    let mut binary = Vec::new();
    for i in 0..3 {
        binary.push(standard(vm, i)?);
    }
    vm.standard_ports = binary;
    Ok(())
}
pub(crate) fn interaction_line(vm: &mut Vm) -> Result<Option<String>> {
    if vm.current_ports.is_empty() {
        reset(vm)?;
    }
    let value = vm.current_ports[0].clone();
    let mut p = port(vm, &value)?;
    check(&p, true, true)?;
    if callbacks(vm, &p)? {
        return Err(fail("Interactive command input must be a host stream"));
    }
    let mut line = String::new();
    loop {
        fill(vm, &value, &mut p, 1)?;
        let Some(c) = p.data.get(p.position).copied() else {
            store(vm, &value, p)?;
            return Ok(if line.is_empty() { None } else { Some(line) });
        };
        p.position += 1;
        if c == crate::codecs::BAD {
            store(vm, &value, p)?;
            return Err(Error::new(ErrorKind::Io, "Invalid UTF-8 command input"));
        }
        if c == 10 {
            store(vm, &value, p)?;
            return Ok(Some(line));
        }
        line.push(char::from_u32(c).ok_or_else(|| fail("Invalid input scalar"))?);
        if line.len() > vm.limits.source_bytes {
            store(vm, &value, p)?;
            return Err(Error::new(
                ErrorKind::Resource,
                "Input line exceeds source limit",
            ));
        }
    }
}
fn standard(vm: &mut Vm, index: usize) -> Result<Value> {
    let mut p = Port::new(Vec::new(), false, index == 0, index != 0);
    p.standard = true;
    p.host = Some(index);
    vm.heap.alloc(Object::Port(p))
}
pub(crate) fn store(vm: &mut Vm, value: &Value, mut p: Port) -> Result<()> {
    p.revision = port(vm, value)?
        .revision
        .checked_add(1)
        .ok_or_else(|| Error::new(ErrorKind::Resource, "Port revision limit exceeded"))?;
    vm.heap.replace(value, Object::Port(p))
}
pub(crate) fn io_failure(
    vm: &mut Vm,
    p: Value,
    kind: &str,
    fields: Vec<Value>,
    lexical: bool,
) -> Result<Action> {
    if lexical {
        if let Ok(port) = port(vm, &p) {
            vm.raised_span = Some(crate::SourceSpan::synthetic(
                "<input-port>",
                port.reader_byte,
                port.reader_byte,
                port.reader_line,
                port.reader_column,
            ));
        }
    }
    let mut parts = if matches!(kind, "&i/o-decoding" | "&i/o-encoding") {
        let mut all = vec![p];
        all.extend(fields);
        vec![vm.condition(kind, all)?]
    } else {
        vec![
            vm.condition("&i/o-port", vec![p])?,
            vm.condition(kind, fields)?,
        ]
    };
    if lexical {
        parts.push(vm.condition("&lexical", vec![])?);
    }
    let c = vm.heap.alloc(Object::Condition(parts))?;
    Ok(Action::RaiseCoded(
        c,
        if lexical {
            ErrorKind::Reader
        } else {
            ErrorKind::Io
        },
    ))
}
fn write_data(vm: &mut Vm, value: &Value, data: &[u32], textual: bool) -> Result<Action> {
    let mut p = port(vm, value)?;
    check(&p, false, textual)?;
    vm.charge(data.len() as u64)?;
    if p.custom.is_some() {
        let buffer = result_data(vm, data, textual)?;
        return crate::custom_ports::scheme(vm, "%custom-write", vec![value.clone(), buffer]);
    }
    if let Some(tx) = &p.transcoder {
        let tx = crate::codecs::transcoder(vm, tx)?;
        if let Some(backing) = &p.backing {
            let backing = backing.clone();
            let mut raw = port(vm, &backing)?;
            if raw.custom.is_some() {
                let text = result_data(vm, data, true)?;
                return crate::custom_ports::scheme(
                    vm,
                    "%transcoded-write",
                    vec![value.clone(), backing, text],
                );
            }
            for &c in data {
                match crate::codecs::encode(c, &tx, &mut p.encoder_first) {
                    Ok(bytes) => {
                        if let Some(index) = raw.host {
                            vm.host_write(
                                value.clone(),
                                if index == 2 {
                                    crate::HostStream::Error
                                } else {
                                    crate::HostStream::Output
                                },
                                &bytes.iter().map(|b| *b as u8).collect::<Vec<_>>(),
                            )?;
                        } else {
                            append(vm, &mut raw, &bytes)?;
                        }
                    }
                    Err(c) => {
                        store(vm, &backing, raw)?;
                        store(vm, value, p)?;
                        return io_failure(
                            vm,
                            value.clone(),
                            "&i/o-encoding",
                            vec![Value::Character(char::from_u32(c).expect("encoder scalar"))],
                            false,
                        );
                    }
                }
            }
            store(vm, &backing, raw)?;
            store(vm, value, p)?;
            return ret(Value::Unspecified);
        }
    }
    if let Some(index) = p.host {
        vm.host_write(
            value.clone(),
            if index == 2 {
                crate::HostStream::Error
            } else {
                crate::HostStream::Output
            },
            &data.iter().map(|b| *b as u8).collect::<Vec<_>>(),
        )?;
    } else {
        append(vm, &mut p, data)?;
        store(vm, value, p)?;
    }
    ret(Value::Unspecified)
}
fn append(vm: &Vm, p: &mut Port, data: &[u32]) -> Result<()> {
    let end = p
        .position
        .checked_add(data.len())
        .ok_or_else(|| fail("Port position overflow"))?;
    if end > vm.limits.heap_bytes / 4 {
        return Err(Error::new(
            ErrorKind::Resource,
            "Port buffer limit exceeded",
        ));
    }
    p.data.resize(p.data.len().max(end), 0);
    p.data[p.position..end].copy_from_slice(data);
    p.position = end;
    Ok(())
}
fn transcode(vm: &mut Vm, value: &Value, tx: &Value) -> Result<Value> {
    crate::codecs::transcoder(vm, tx)?;
    let mut raw = port(vm, value)?;
    if raw.closed || raw.textual {
        return Err(fail("Expected open binary port"));
    }
    let mut p = Port::new(Vec::new(), true, raw.input, raw.output);
    p.file = raw.file;
    p.buffer_mode = raw.buffer_mode.clone();
    p.transcoder = Some(tx.clone());
    p.backing = Some(if raw.custom.is_some() || raw.host.is_some() {
        vm.heap.alloc(Object::Port(raw.clone()))?
    } else {
        value.clone()
    });
    let result = vm.heap.alloc(Object::Port(p))?;
    raw.closed = true;
    store(vm, value, raw)?;
    Ok(result)
}
/// 解码错误作为内部事件缓冲；只有读取到该位置时才向 Scheme 抛出。
fn fill(vm: &mut Vm, value: &Value, p: &mut Port, count: usize) -> Result<()> {
    if p.host.is_some() && p.input {
        compact_stream(p);
        while p.data.len() - p.position < count && !p.exhausted {
            host_byte(vm, value, p)?;
        }
        return store(vm, value, p.clone());
    }
    let Some(backing) = p.backing.clone() else {
        return Ok(());
    };
    if !p.input || p.exhausted {
        return Ok(());
    }
    let tx = crate::codecs::transcoder(vm, p.transcoder.as_ref().expect("transcoded port"))?;
    let mut raw = port(vm, &backing)?;
    if raw.host.is_some() {
        compact_stream(p);
    }
    while p.data.len() - p.position < count {
        vm.charge(1)?;
        if raw.host.is_some() {
            compact_stream(&mut raw);
        }
        match crate::codecs::next_stream(
            &raw.data,
            &mut raw.position,
            &tx,
            &mut p.decoder,
            raw.host.is_none() || raw.exhausted,
        ) {
            crate::codecs::Step::Need => {
                host_byte(vm, value, &mut raw)?;
            }
            crate::codecs::Step::Unit(c) => {
                if p.data.len() >= vm.limits.heap_bytes / 4 {
                    return Err(Error::new(
                        ErrorKind::Resource,
                        "Decoded port buffer limit exceeded",
                    ));
                }
                p.data.push(c);
            }
            crate::codecs::Step::End => {
                p.exhausted = true;
                break;
            }
        }
    }
    store(vm, &backing, raw)?;
    store(vm, value, p.clone())
}
// 宿主流不支持 seek；只保留未消费的前瞻，不累积整个会话的输入。
fn compact_stream(p: &mut Port) {
    if p.position >= 4096 {
        p.data.drain(..p.position);
        p.position = 0;
    }
}
fn host_byte(vm: &mut Vm, requested: &Value, raw: &mut Port) -> Result<()> {
    vm.charge(1)?;
    if let Some(host) = vm.host_io.clone() {
        let mut byte = [0];
        match host.read(&mut byte) {
            Ok(0) => raw.exhausted = true,
            Ok(1) => {
                if raw.data.len() >= vm.limits.heap_bytes / 4 {
                    return Err(Error::new(
                        ErrorKind::Resource,
                        "Host input buffer limit exceeded",
                    ));
                }
                raw.data.push(byte[0] as u32);
            }
            Ok(_) => {
                return Err(Error::new(
                    ErrorKind::Host,
                    "Host read exceeded buffer size",
                ));
            }
            Err(cause) => return Err(vm.host_failure(requested.clone(), true, cause)),
        }
    } else {
        raw.exhausted = true;
    }
    vm.cancellation.check()
}
fn callbacks(vm: &Vm, p: &Port) -> Result<bool> {
    Ok(p.custom.is_some()
        || p.backing
            .as_ref()
            .map(|b| port(vm, b).map(|raw| raw.custom.is_some()))
            .transpose()?
            .unwrap_or(false))
}
fn transcoded_call(vm: &mut Vm, name: &str, a: Bundle) -> Result<Action> {
    let n = match name {
        "%transcoded-encode" | "%transcoded-check" | "%transcoded-read-state" => 2,
        "%transcoded-byte" => 3,
        _ => 1,
    };
    arity(&a, n, n)?;
    let mut p = port(vm, &a[0])?;
    if p.closed {
        return Err(fail("Closed transcoded port"));
    }
    let tx = crate::codecs::transcoder(
        vm,
        p.transcoder
            .as_ref()
            .ok_or_else(|| fail("Expected transcoded port"))?,
    )?;
    if matches!(name, "%transcoded-byte" | "%transcoded-check")
        && vm.number(&a[1])?.as_integer()? != p.revision.into()
    {
        return Err(fail(
            "Transcoded port changed during callback or continuation reentry",
        ));
    }
    let value = match name {
        "%transcoded-owner" => p
            .backing
            .ok_or_else(|| fail("Transcoded port has no owner"))?,
        "%transcoded-token" => vm.num(Number::Exact(num_rational::BigRational::from_integer(
            p.revision.into(),
        )))?,
        "%transcoded-check" => {
            store(vm, &a[0], p)?;
            Value::Unspecified
        }
        "%transcoded-encode" => {
            check(&p, false, true)?;
            let c = character(&a[1])?;
            let bytes = match crate::codecs::encode(c as u32, &tx, &mut p.encoder_first) {
                Ok(bytes) => bytes,
                Err(_) => {
                    return io_failure(
                        vm,
                        a[0].clone(),
                        "&i/o-encoding",
                        vec![a[1].clone()],
                        false,
                    );
                }
            };
            let result = result_data(vm, &bytes, false)?;
            store(vm, &a[0], p)?;
            result
        }
        "%transcoded-read-state" => {
            check(&p, true, true)?;
            let next = if let Some(c) = p.ahead.first().copied() {
                crate::codecs::Step::Unit(c)
            } else {
                crate::codecs::next_stream(
                    &p.data,
                    &mut p.position,
                    &tx,
                    &mut p.decoder,
                    p.exhausted,
                )
            };
            let result = match next {
                crate::codecs::Step::Need => Value::Boolean(false),
                crate::codecs::Step::End => vm.eof.clone(),
                crate::codecs::Step::Unit(c) => {
                    if a[1].truth() {
                        if !p.ahead.is_empty() {
                            p.ahead.remove(0);
                        }
                    } else if p.ahead.is_empty() {
                        p.ahead.push(c);
                    }
                    if c == crate::codecs::BAD {
                        p.ahead.clear();
                        store(vm, &a[0], p)?;
                        return io_failure(vm, a[0].clone(), "&i/o-decoding", vec![], false);
                    }
                    Value::Character(char::from_u32(c).expect("decoder scalar"))
                }
            };
            if p.position >= 4096 {
                p.data.drain(..p.position);
                p.position = 0;
            }
            store(vm, &a[0], p)?;
            result
        }
        "%transcoded-byte" => {
            if a[2] == vm.eof {
                p.exhausted = true;
            } else {
                let b = integer(vm, &a[2], 255)?;
                p.data.push(b as u32);
            }
            store(vm, &a[0], p)?;
            Value::Unspecified
        }
        _ => return Err(Error::new(ErrorKind::State, "Unknown transcoded operation")),
    };
    ret(value)
}
pub(crate) fn write_text(vm: &mut Vm, value: Option<Value>, text: &str) -> Result<Action> {
    let value = value.unwrap_or_else(|| vm.current_ports[1].clone());
    write_data(
        vm,
        &value,
        &text.chars().map(|c| c as u32).collect::<Vec<_>>(),
        true,
    )
}
fn reader_call(vm: &mut Vm, name: &str, a: Bundle) -> Result<Action> {
    let count = match name {
        "%port-sequence" => 4,
        "%port-account" | "%port-token-size" => 3,
        _ => 2,
    };
    arity(&a, count, count)?;
    let value = match name {
        "%port-depth" => {
            vm.number(&a[1])?
                .as_index(vm.limits.syntax_depth)
                .map_err(|_| {
                    Error::new(
                        ErrorKind::Resource,
                        "Datum or comment nesting limit exceeded",
                    )
                })?;
            Value::Unspecified
        }
        "%port-account" | "%port-token-size" => {
            let old = integer(vm, &a[1], usize::MAX)?;
            let added = if let Value::Character(c) = a[2] {
                if name == "%port-account" {
                    c.len_utf8()
                } else {
                    c.len_utf16()
                }
            } else {
                0
            };
            let total = old.saturating_add(added);
            if name == "%port-account" {
                if let Value::Character(c) = a[2] {
                    let mut p = port(vm, &a[0])?;
                    p.reader_byte = p.reader_byte.saturating_add(c.len_utf8());
                    match c {
                        '\r' => {
                            p.reader_line += 1;
                            p.reader_column = 1;
                        }
                        '\n' | '\u{85}' if p.reader_cr => {}
                        '\n' | '\u{85}' | '\u{2028}' | '\u{2029}' => {
                            p.reader_line += 1;
                            p.reader_column = 1;
                        }
                        _ => p.reader_column += 1,
                    }
                    p.reader_cr = c == '\r';
                    store(vm, &a[0], p)?;
                }
            }
            if total
                > if name == "%port-account" {
                    vm.limits.source_bytes
                } else {
                    65536
                }
            {
                return Err(Error::new(
                    ErrorKind::Resource,
                    "Port reader source or token size limit exceeded",
                ));
            }
            number(vm, total)?
        }
        "%port-read-failure" => return io_failure(vm, a[0].clone(), "&i/o-read", vec![], true),
        "%port-read-atom" => {
            let text: String = string(vm, &a[1])?.iter().collect();
            match crate::reader::read_one(&text, &vm.limits) {
                Ok((Some(datum), bytes)) if bytes == text.len() => vm.import(&datum, true, 0)?,
                Err(e) if e.kind == ErrorKind::Resource => return Err(e),
                _ => return io_failure(vm, a[0].clone(), "&i/o-read", vec![], true),
            }
        }
        "%port-sequence" => {
            let kind = integer(vm, &a[1], 2)?;
            let items = vm.elements(&a[2])?;
            match kind {
                0 => vm.list(&items, a[3].clone(), true)?,
                1 if a[3] == Value::Nil => vm.heap.alloc(Object::Vector(items, true))?,
                2 if a[3] == Value::Nil => {
                    let data = items
                        .iter()
                        .map(|v| integer(vm, v, 255).map(|n| n as u8))
                        .collect::<Result<Vec<_>>>();
                    match data {
                        Ok(data) => vm.heap.alloc(Object::Bytevector(data, true))?,
                        Err(_) => return io_failure(vm, a[0].clone(), "&i/o-read", vec![], true),
                    }
                }
                _ => return io_failure(vm, a[0].clone(), "&i/o-read", vec![], true),
            }
        }
        "%port-look" => {
            let mut p = port(vm, &a[0])?;
            check(&p, true, true)?;
            let offset = integer(vm, &a[1], vm.limits.source_bytes)?;
            if p.custom.is_some() {
                if let Some(c) = p.data.get(p.position + offset) {
                    Value::Character(char::from_u32(*c).expect("port scalar"))
                } else if p.exhausted {
                    p.exhausted = false;
                    store(vm, &a[0], p)?;
                    vm.eof.clone()
                } else {
                    Value::Boolean(false)
                }
            } else if p
                .backing
                .as_ref()
                .map(|v| port(vm, v).map(|p| p.custom.is_some()))
                .transpose()?
                .unwrap_or(false)
            {
                let tx =
                    crate::codecs::transcoder(vm, p.transcoder.as_ref().expect("transcoded port"))?;
                while p.ahead.len() <= offset {
                    match crate::codecs::next_stream(
                        &p.data,
                        &mut p.position,
                        &tx,
                        &mut p.decoder,
                        p.exhausted,
                    ) {
                        crate::codecs::Step::Unit(c) => {
                            if c == crate::codecs::BAD {
                                store(vm, &a[0], p)?;
                                return io_failure(
                                    vm,
                                    a[0].clone(),
                                    "&i/o-decoding",
                                    vec![],
                                    false,
                                );
                            }
                            p.ahead.push(c);
                        }
                        crate::codecs::Step::End => {
                            store(vm, &a[0], p)?;
                            return ret(vm.eof.clone());
                        }
                        crate::codecs::Step::Need => {
                            store(vm, &a[0], p)?;
                            return ret(Value::Boolean(false));
                        }
                    }
                }
                let result =
                    Value::Character(char::from_u32(p.ahead[offset]).expect("decoder scalar"));
                store(vm, &a[0], p)?;
                result
            } else {
                fill(vm, &a[0], &mut p, offset + 1)?;
                match p.data.get(p.position + offset) {
                    Some(c) if *c == crate::codecs::BAD => {
                        return io_failure(vm, a[0].clone(), "&i/o-decoding", vec![], false);
                    }
                    Some(c) => Value::Character(char::from_u32(*c).expect("port scalar")),
                    None => vm.eof.clone(),
                }
            }
        }
        _ => {
            return Err(Error::new(
                ErrorKind::State,
                "Unknown port reader operation",
            ));
        }
    };
    ret(value)
}
pub(crate) fn call(vm: &mut Vm, name: &str, a: Bundle) -> Result<Action> {
    if name == "%file-buffer-mode!" {
        arity(&a, 2, 2)?;
        let mut p = port(vm, &a[0])?;
        let Value::Symbol(mode) = &a[1] else {
            return Err(fail("Expected buffer mode"));
        };
        p.buffer_mode = Some(mode.clone());
        store(vm, &a[0], p)?;
        return ret(Value::Unspecified);
    }
    if name.starts_with("%port-") {
        return reader_call(vm, name, a);
    }
    if name.starts_with("%transcoded-") {
        return transcoded_call(vm, name, a);
    }
    match name {
        "eof-object" => {
            arity(&a, 0, 0)?;
            return ret(vm.eof.clone());
        }
        "eof-object?" => {
            arity(&a, 1, 1)?;
            return ret(Value::Boolean(a[0] == vm.eof));
        }
        "port?" | "input-port?" | "output-port?" | "textual-port?" | "binary-port?" => {
            arity(&a, 1, 1)?;
            let yes = port(vm, &a[0]).is_ok_and(|p| match name {
                "input-port?" => p.input,
                "output-port?" => p.output,
                "textual-port?" => p.textual,
                "binary-port?" => !p.textual,
                _ => true,
            });
            return ret(Value::Boolean(yes));
        }
        "buffer-mode?" => {
            arity(&a, 1, 1)?;
            return ret(Value::Boolean(
                matches!(&a[0], Value::Symbol(s) if matches!(s.as_str(), "none" | "line" | "block")),
            ));
        }
        "current-input-port"
        | "standard-input-port"
        | "current-output-port"
        | "standard-output-port"
        | "current-error-port"
        | "standard-error-port" => {
            arity(&a, 0, 0)?;
            let index = if name.contains("input") {
                0
            } else if name.contains("output") {
                1
            } else {
                2
            };
            return if name.starts_with("standard-") {
                ret(standard(vm, index)?)
            } else {
                ret(vm.current_ports[index].clone())
            };
        }
        "open-string-input-port" | "open-bytevector-input-port" => {
            let textual = name == "open-string-input-port";
            arity(&a, 1, if textual { 1 } else { 2 })?;
            let data = if textual {
                string(vm, &a[0])?.into_iter().map(|c| c as u32).collect()
            } else {
                bv(vm, &a[0])?.into_iter().map(u32::from).collect()
            };
            let p = vm
                .heap
                .alloc(Object::Port(Port::new(data, textual, true, false)))?;
            let p = if let Some(tx) = a.get(1).filter(|v| **v != Value::Boolean(false)) {
                transcode(vm, &p, tx)?
            } else {
                p
            };
            return ret(p);
        }
        "transcoded-port" => {
            arity(&a, 2, 2)?;
            let p = transcode(vm, &a[0], &a[1])?;
            return ret(p);
        }
        "%open-output-port" => {
            arity(&a, 1, 1)?;
            let p = vm.heap.alloc(Object::Port(Port::new(
                Vec::new(),
                a[0].truth(),
                false,
                true,
            )))?;
            return ret(p);
        }
        _ => {}
    }
    let optional = matches!(name, "read" | "read-char" | "peek-char");
    let value = if optional {
        arity(&a, 0, 1)?;
        a.first().unwrap_or(&vm.current_ports[0]).clone()
    } else {
        arity(&a, 1, usize::MAX)?;
        a[0].clone()
    };
    let mut p = port(vm, &value)?;
    match name {
        "port-transcoder" => {
            arity(&a, 1, 1)?;
            return ret(p.transcoder.unwrap_or(Value::Boolean(false)));
        }
        "close-port" | "close-input-port" | "close-output-port" => {
            arity(&a, 1, 1)?;
            if name == "close-input-port" && !p.input || name == "close-output-port" && !p.output {
                return Err(fail("Wrong port direction"));
            }
            if p.closed {
                return ret(Value::Unspecified);
            }
            p.closed = true;
            if let Some(backing) = &p.backing {
                let backing = backing.clone();
                if port(vm, &backing)?.custom.is_some() {
                    store(vm, &value, p)?;
                    return Ok(Action::Apply(Value::Primitive("close-port"), vec![backing]));
                }
            }
            if let Some(handlers) = &p.custom {
                let callback = handlers[4].clone();
                p.data.clear();
                p.position = 0;
                store(vm, &value, p)?;
                if callback == Value::Boolean(false) {
                    return ret(Value::Unspecified);
                }
                return crate::custom_ports::scheme(vm, "%custom-close", vec![value, callback]);
            }
        }
        "port-has-port-position?" | "port-has-set-port-position!?" => {
            arity(&a, 1, 1)?;
            return ret(Value::Boolean(if let Some(handlers) = &p.custom {
                handlers[if name == "port-has-port-position?" {
                    2
                } else {
                    3
                }] != Value::Boolean(false)
            } else {
                !p.standard && p.backing.is_none()
            }));
        }
        "port-position" => {
            arity(&a, 1, 1)?;
            if p.custom.is_some() {
                check(&p, p.input, p.textual)?;
                return crate::custom_ports::scheme(vm, "%custom-position", vec![value]);
            }
            if p.closed || p.standard || p.backing.is_some() {
                return Err(fail("Port has no position"));
            }
            let n = number(vm, p.position)?;
            return ret(n);
        }
        "set-port-position!" => {
            arity(&a, 2, 2)?;
            if p.custom.is_some() {
                check(&p, p.input, p.textual)?;
                return crate::custom_ports::scheme(
                    vm,
                    "%custom-set-position",
                    vec![value, a[1].clone()],
                );
            }
            if p.closed || p.standard || p.backing.is_some() {
                return Err(fail("Port has no settable position"));
            }
            vm.number(&a[1])?.as_integer()?;
            match integer(vm, &a[1], p.data.len()) {
                Ok(pos) => p.position = pos,
                Err(_) => {
                    return io_failure(
                        vm,
                        value,
                        "&i/o-invalid-position",
                        vec![a[1].clone()],
                        false,
                    );
                }
            }
        }
        "%extract-output-port" => {
            arity(&a, 1, 1)?;
            if !p.output || p.standard {
                return Err(fail("Not an extractable output port"));
            }
            let result = result_data(vm, &p.data, p.textual)?;
            p.data.clear();
            p.position = 0;
            store(vm, &value, p)?;
            return ret(result);
        }
        "flush-output-port" | "output-port-buffer-mode" => {
            arity(&a, 1, 1)?;
            check(&p, false, p.textual)?;
            if name == "flush-output-port" {
                let host_index = p.host.or_else(|| {
                    p.backing
                        .as_ref()
                        .and_then(|backing| port(vm, backing).ok()?.host)
                });
                if let (Some(index), Some(host)) = (host_index, vm.host_io.clone()) {
                    if let Err(cause) = host.flush(if index == 2 {
                        crate::HostStream::Error
                    } else {
                        crate::HostStream::Output
                    }) {
                        return Err(vm.host_failure(value.clone(), false, cause));
                    }
                }
                if let Some(backing) = &p.backing {
                    if port(vm, backing)?.custom.is_some() {
                        return Ok(Action::Apply(
                            Value::Primitive("flush-output-port"),
                            vec![backing.clone()],
                        ));
                    }
                }
            }
            return ret(if name == "output-port-buffer-mode" {
                Value::Symbol(p.buffer_mode.unwrap_or_else(|| "none".into()))
            } else {
                Value::Unspecified
            });
        }
        "port-eof?" => {
            arity(&a, 1, 1)?;
            check(&p, true, p.textual)?;
            if callbacks(vm, &p)? {
                return crate::custom_ports::scheme(vm, "%custom-eof", vec![value]);
            }
            fill(vm, &value, &mut p, 1)?;
            if p.data.get(p.position) == Some(&crate::codecs::BAD) {
                p.position += 1;
                store(vm, &value, p)?;
                return io_failure(vm, value, "&i/o-decoding", vec![], false);
            }
            return ret(Value::Boolean(p.position >= p.data.len()));
        }
        "get-char" | "lookahead-char" | "read-char" | "peek-char" | "get-u8" | "lookahead-u8" => {
            if !optional {
                arity(&a, 1, 1)?;
            }
            let textual = !matches!(name, "get-u8" | "lookahead-u8");
            check(&p, true, textual)?;
            if callbacks(vm, &p)? {
                return crate::custom_ports::scheme(
                    vm,
                    "%stream-unit",
                    vec![
                        value,
                        Value::Boolean(!matches!(
                            name,
                            "lookahead-char" | "peek-char" | "lookahead-u8"
                        )),
                    ],
                );
            }
            fill(vm, &value, &mut p, 1)?;
            let Some(c) = p.data.get(p.position).copied() else {
                return ret(vm.eof.clone());
            };
            if c == crate::codecs::BAD {
                p.position += 1;
                store(vm, &value, p)?;
                return io_failure(vm, value, "&i/o-decoding", vec![], false);
            }
            if !matches!(name, "lookahead-char" | "peek-char" | "lookahead-u8") {
                p.position += 1;
                store(vm, &value, p)?;
            }
            let result = if textual {
                Value::Character(char::from_u32(c).expect("port scalar"))
            } else {
                number(vm, c as usize)?
            };
            return ret(result);
        }
        "get-datum" | "read" => {
            if !optional {
                arity(&a, 1, 1)?;
            }
            check(&p, true, true)?;
            let streaming = p.host.is_some()
                || p.backing
                    .as_ref()
                    .map(|b| port(vm, b).map(|raw| raw.host.is_some()))
                    .transpose()?
                    .unwrap_or(false);
            if callbacks(vm, &p)? || streaming {
                return crate::custom_ports::scheme(vm, "%port-datum", vec![value]);
            }
            fill(vm, &value, &mut p, usize::MAX)?;
            let available = p.data[p.position..]
                .iter()
                .position(|c| *c == crate::codecs::BAD)
                .map(|i| p.position + i)
                .unwrap_or(p.data.len());
            let source: String = p.data[p.position..available]
                .iter()
                .map(|c| char::from_u32(*c).expect("port scalar"))
                .collect();
            match crate::reader::read_one(&source, &vm.limits) {
                Ok((datum, bytes)) => {
                    if datum.is_none() && available < p.data.len() {
                        p.position = available + 1;
                        store(vm, &value, p)?;
                        return io_failure(vm, value, "&i/o-decoding", vec![], false);
                    }
                    let v = match datum {
                        Some(d) => vm.import(&d, true, 0)?,
                        None => vm.eof.clone(),
                    };
                    p.position += source[..bytes].chars().count();
                    store(vm, &value, p)?;
                    return ret(v);
                }
                Err(e) if e.kind == ErrorKind::Reader && available < p.data.len() => {
                    p.position = available + 1;
                    store(vm, &value, p)?;
                    return io_failure(vm, value, "&i/o-decoding", vec![], false);
                }
                Err(e) if e.kind == ErrorKind::Reader => {
                    return io_failure(vm, value, "&i/o-read", vec![], true);
                }
                Err(e) => return Err(e),
            }
        }
        "get-string-n"
        | "get-string-all"
        | "get-line"
        | "get-bytevector-n"
        | "get-bytevector-all"
        | "get-bytevector-some"
        | "get-string-n!"
        | "get-bytevector-n!" => {
            let textual = name.starts_with("get-string") || name == "get-line";
            check(&p, true, textual)?;
            let into = name.ends_with('!');
            let count = if into {
                arity(&a, 4, 4)?;
                let len = match vm.heap.get(&a[1])? {
                    Object::String(s, true) if textual => s.len(),
                    Object::Bytevector(b, true) if !textual => b.len(),
                    _ => return Err(fail("Expected mutable input buffer")),
                };
                let start = integer(vm, &a[2], len)?;
                integer(vm, &a[3], len - start)?
            } else if name.ends_with("-n") {
                arity(&a, 2, 2)?;
                integer(vm, &a[1], vm.limits.heap_bytes / 4)?
            } else {
                arity(&a, 1, 1)?;
                if name == "get-bytevector-some" {
                    1
                } else {
                    usize::MAX
                }
            };
            if callbacks(vm, &p)? {
                if name == "get-line" {
                    return crate::custom_ports::scheme(vm, "%custom-line", vec![value]);
                }
                let n = number(vm, count.min(vm.limits.heap_bytes / 4))?;
                return if into {
                    crate::custom_ports::scheme(
                        vm,
                        "%custom-read-into",
                        vec![value, a[1].clone(), a[2].clone(), n],
                    )
                } else {
                    crate::custom_ports::scheme(vm, "%custom-read", vec![value, n])
                };
            }
            if name == "get-line" {
                loop {
                    if p.data[p.position..].contains(&10) {
                        break;
                    }
                    let available = p.data.len() - p.position;
                    fill(vm, &value, &mut p, available + 1)?;
                    if p.data.len() - p.position == available {
                        break;
                    }
                }
            } else {
                fill(vm, &value, &mut p, count)?;
            }
            if count != 0 && p.position == p.data.len() {
                return ret(vm.eof.clone());
            }
            let mut end = p.position + count.min(p.data.len() - p.position);
            let mut consumed = end;
            if name == "get-line" {
                let scan_end = end;
                for index in p.position..scan_end {
                    vm.charge(1)?;
                    if p.data[index] == 10 {
                        end = index;
                        consumed = end + 1;
                        break;
                    }
                }
            } else {
                vm.charge((end - p.position) as u64)?;
            }
            if let Some(i) = p.data[p.position..end]
                .iter()
                .position(|c| *c == crate::codecs::BAD)
            {
                p.position += i + 1;
                store(vm, &value, p)?;
                return io_failure(vm, value, "&i/o-decoding", vec![], false);
            }
            let result = if into {
                let start = integer(vm, &a[2], usize::MAX)?;
                let mut object = vm.heap.get(&a[1])?.clone();
                match &mut object {
                    Object::String(s, _) => {
                        for (i, c) in p.data[p.position..end].iter().enumerate() {
                            s[start + i] = char::from_u32(*c).expect("port scalar");
                        }
                    }
                    Object::Bytevector(b, _) => {
                        for (i, c) in p.data[p.position..end].iter().enumerate() {
                            b[start + i] = *c as u8;
                        }
                    }
                    _ => unreachable!(),
                }
                vm.heap.replace(&a[1], object)?;
                number(vm, end - p.position)?
            } else {
                result_data(vm, &p.data[p.position..end], textual)?
            };
            p.position = consumed;
            store(vm, &value, p)?;
            return ret(result);
        }
        "put-char" | "put-u8" | "put-string" | "put-bytevector" | "put-datum" => {
            arity(
                &a,
                2,
                if matches!(name, "put-string" | "put-bytevector") {
                    4
                } else {
                    2
                },
            )?;
            let textual = !matches!(name, "put-u8" | "put-bytevector");
            check(&p, false, textual)?;
            let data: Vec<u32> = match name {
                "put-char" => vec![character(&a[1])? as u32],
                "put-u8" => vec![integer(vm, &a[1], 255)? as u32],
                "put-datum" => vm.render(&a[1], false)?.chars().map(|c| c as u32).collect(),
                "put-string" => string(vm, &a[1])?.into_iter().map(|c| c as u32).collect(),
                _ => bv(vm, &a[1])?.into_iter().map(u32::from).collect(),
            };
            let start = if let Some(v) = a.get(2) {
                integer(vm, v, data.len())?
            } else {
                0
            };
            let count = if let Some(v) = a.get(3) {
                integer(vm, v, data.len() - start)?
            } else {
                data.len() - start
            };
            return write_data(vm, &value, &data[start..start + count], textual);
        }
        _ => return Err(Error::new(ErrorKind::State, "Unknown port primitive")),
    }
    store(vm, &value, p)?;
    ret(Value::Unspecified)
}
