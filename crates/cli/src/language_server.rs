use crate::{
    api_catalog::ApiCatalog,
    formatter,
    json_io::{self, FrameError},
    language_document::{LanguageDocument, Position},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read, Write},
};

enum ServerError {
    Protocol(i32, String),
    Output(io::Error),
}
impl From<io::Error> for ServerError {
    fn from(error: io::Error) -> Self {
        Self::Output(error)
    }
}
type ProtocolResult<T> = Result<T, ServerError>;
fn invalid(message: &str) -> ServerError {
    ServerError::Protocol(-32602, message.into())
}
fn object<'a>(value: &'a Value, key: &str) -> ProtocolResult<&'a Value> {
    value
        .get(key)
        .filter(|v| v.is_object())
        .ok_or_else(|| invalid(&format!("Expected object: {key}")))
}
fn string<'a>(value: &'a Value, key: &str) -> ProtocolResult<&'a str> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| invalid(&format!("Expected string: {key}")))
}
fn integer(value: &Value, key: &str) -> ProtocolResult<i64> {
    fn exact(number: &serde_json::Number) -> Option<i64> {
        let text = number.to_string();
        let (coefficient, exponent) = text.split_once(['e', 'E']).unwrap_or((&text, "0"));
        let negative = coefficient.starts_with('-');
        let coefficient = coefficient.strip_prefix('-').unwrap_or(coefficient);
        let fraction = coefficient
            .split_once('.')
            .map_or(0, |(_, right)| right.len());
        let digits = coefficient.replace('.', "");
        let digits = digits.trim_start_matches('0');
        if digits.is_empty() {
            return Some(0);
        }
        let significant = digits.trim_end_matches('0');
        let power = exponent
            .parse::<i64>()
            .ok()?
            .checked_sub(i64::try_from(fraction).ok()?)?
            .checked_add(i64::try_from(digits.len() - significant.len()).ok()?)?;
        if power < 0
            || significant
                .len()
                .checked_add(usize::try_from(power).ok()?)?
                > 10
        {
            return None;
        }
        let magnitude = significant
            .parse::<i64>()
            .ok()?
            .checked_mul(10i64.checked_pow(u32::try_from(power).ok()?)?)?;
        let result = if negative { -magnitude } else { magnitude };
        i32::try_from(result).ok().map(i64::from)
    }
    value
        .get(key)
        .and_then(Value::as_number)
        .and_then(exact)
        .ok_or_else(|| invalid(&format!("Expected integer: {key}")))
}
fn position(position: Position) -> Value {
    json!({"line":position.line,"character":position.character})
}
fn range(document: &LanguageDocument, start: usize, end: usize) -> Value {
    json!({"start":position(document.position(start)),"end":position(document.position(end))})
}

/// 有界同步stdio服务，所有编辑器请求只读取静态索引，不执行Scheme或宏。
pub struct LanguageServer<R, W> {
    input: R,
    output: W,
    api: ApiCatalog,
    documents: BTreeMap<String, LanguageDocument>,
    initialized: bool,
    shutdown: bool,
}
impl<R: Read, W: Write> LanguageServer<R, W> {
    pub fn new(input: R, output: W) -> io::Result<Self> {
        Ok(Self {
            input,
            output,
            api: ApiCatalog::new()?,
            documents: BTreeMap::new(),
            initialized: false,
            shutdown: false,
        })
    }
    pub fn run(&mut self) -> io::Result<i32> {
        loop {
            let message = match json_io::read(&mut self.input) {
                Ok(Some(value)) => value,
                Ok(None) => return Ok(i32::from(!self.shutdown)),
                Err(FrameError::Parse(message)) => {
                    self.error(Value::Null, -32700, &message)?;
                    continue;
                }
                Err(FrameError::Io(error)) => return Err(error),
            };
            if !message.is_object() {
                self.error(Value::Null, -32600, "Expected JSON-RPC object")?;
                continue;
            }
            let id = message.get("id");
            if id.is_some_and(|id| !id.is_null() && !id.is_string() && !id.is_number()) {
                self.error(Value::Null, -32600, "Invalid request identifier")?;
                continue;
            }
            let method = match string(&message, "method") {
                Ok(method) if message["jsonrpc"].as_str() == Some("2.0") => method,
                _ => {
                    self.error(
                        id.cloned().unwrap_or(Value::Null),
                        -32600,
                        "Invalid JSON-RPC request",
                    )?;
                    continue;
                }
            };
            if method == "exit" {
                return Ok(i32::from(!self.shutdown));
            }
            let result = self.dispatch(method, id.is_some(), &message);
            match result {
                Ok(Some(result)) => self.result(id.cloned().unwrap_or(Value::Null), result)?,
                Ok(None) => {}
                Err(ServerError::Output(error)) => return Err(error),
                Err(ServerError::Protocol(code, detail)) => {
                    if let Some(id) = id {
                        self.error(id.clone(), code, &detail)?;
                    } else if code == -32602 {
                        self.rejected_document(method, &message, &detail)?;
                    }
                }
            }
        }
    }
    fn dispatch(
        &mut self,
        method: &str,
        request: bool,
        message: &Value,
    ) -> ProtocolResult<Option<Value>> {
        if method == "initialize" {
            if !request {
                return Ok(None);
            }
            if self.initialized {
                return Err(ServerError::Protocol(-32600, "Already initialized".into()));
            }
            self.initialized = true;
            return Ok(Some(
                json!({"capabilities":{"positionEncoding":"utf-16","textDocumentSync":{"openClose":true,"change":1},"completionProvider":{"resolveProvider":false},"definitionProvider":true,"hoverProvider":true,"documentSymbolProvider":true,"documentFormattingProvider":true,"experimental":{"analysis":"reader-and-static-lexical-bindings","executesTransformers":false,"sourceHash":"SHA-256 of exact UTF-8 source"}},"serverInfo":{"name":"parrot-scheme-rust","version":env!("CARGO_PKG_VERSION")}}),
            ));
        }
        if !self.initialized {
            return Err(ServerError::Protocol(
                -32002,
                "Server is not initialized".into(),
            ));
        }
        if self.shutdown {
            return Err(ServerError::Protocol(-32600, "Server is shut down".into()));
        }
        if method == "shutdown" {
            if request {
                self.shutdown = true;
                self.documents.clear();
                return Ok(Some(Value::Null));
            }
            return Ok(None);
        }
        if matches!(method, "initialized" | "$/cancelRequest" | "$/setTrace") {
            return if request {
                Err(ServerError::Protocol(
                    -32601,
                    "Notification-only method".into(),
                ))
            } else {
                Ok(None)
            };
        }
        if request
            && matches!(
                method,
                "textDocument/didOpen" | "textDocument/didChange" | "textDocument/didClose"
            )
        {
            return Err(ServerError::Protocol(
                -32601,
                "Notification-only method".into(),
            ));
        }
        let empty = json!({});
        let params = if message.get("params").is_some() {
            object(message, "params")?
        } else {
            &empty
        };
        match method {
            "textDocument/didOpen" => {
                if !request {
                    let item = object(params, "textDocument")?;
                    let uri = string(item, "uri")?;
                    if self.documents.contains_key(uri) {
                        return Err(invalid("Document already open"));
                    }
                    self.replace(uri, integer(item, "version")?, string(item, "text")?)?;
                }
            }
            "textDocument/didChange" => {
                if !request {
                    self.change(params)?;
                }
            }
            "textDocument/didClose" => {
                if !request {
                    let uri = string(object(params, "textDocument")?, "uri")?;
                    self.documents.remove(uri);
                    self.publish(uri)?;
                }
            }
            "textDocument/completion"
            | "textDocument/definition"
            | "textDocument/hover"
            | "textDocument/documentSymbol"
            | "textDocument/formatting" => {
                if request {
                    return self.query(method, params).map(Some);
                }
            }
            _ => {
                return Err(ServerError::Protocol(
                    -32601,
                    format!("Unsupported method: {method}"),
                ));
            }
        }
        Ok(None)
    }
    fn replace(&mut self, uri: &str, version: i64, text: &str) -> ProtocolResult<()> {
        if uri.encode_utf16().count() > 4096 || text.encode_utf16().count() > 1_048_576 {
            return Err(invalid("Document limit exceeded"));
        }
        let others = self
            .documents
            .values()
            .filter(|d| d.uri != uri)
            .collect::<Vec<_>>();
        let size: usize = others.iter().map(|d| d.text.encode_utf16().count()).sum();
        let nodes: usize = others.iter().map(|d| d.indexed_nodes).sum();
        if others.len() >= 32 || size + text.encode_utf16().count() > 8_388_608 {
            return Err(invalid("Workspace document limit exceeded"));
        }
        let document = LanguageDocument::with_node_limit(
            uri,
            version,
            text,
            50000.min(100000usize.saturating_sub(nodes)),
        );
        self.documents.insert(uri.into(), document);
        self.publish(uri)?;
        Ok(())
    }
    fn change(&mut self, params: &Value) -> ProtocolResult<()> {
        let item = object(params, "textDocument")?;
        let uri = string(item, "uri")?;
        let previous = self
            .documents
            .get(uri)
            .ok_or_else(|| invalid("Document is not open"))?;
        let version = integer(item, "version")?;
        if version <= previous.version {
            return Ok(());
        }
        let changes = params
            .get("contentChanges")
            .and_then(Value::as_array)
            .filter(|a| a.len() == 1)
            .ok_or_else(|| invalid("Expected one full-text change"))?;
        let first = &changes[0];
        if !first.is_object() {
            return Err(invalid("Expected full-text change object"));
        }
        if first.get("range").is_some() || first.get("rangeLength").is_some() {
            return Err(invalid("Incremental text changes are unsupported"));
        }
        self.replace(uri, version, string(first, "text")?)
    }
    fn query(&self, method: &str, params: &Value) -> ProtocolResult<Value> {
        let uri = string(object(params, "textDocument")?, "uri")?;
        let document = self
            .documents
            .get(uri)
            .ok_or_else(|| invalid("Document is not open"))?;
        if method == "textDocument/documentSymbol" {
            return Ok(Value::Array(document.declarations.iter().map(|b| { let r=range(document,document.utf16(b.declaration.start_byte),document.utf16(b.declaration.end_byte)); json!({"name":b.name,"kind":if b.syntax {12} else {13},"range":r,"selectionRange":r}) }).collect()));
        }
        if method == "textDocument/formatting" {
            let formatted = formatter::format_source(uri, &document.text)
                .map_err(|e| invalid(&e.to_string()))?;
            return Ok(if formatted == document.text {
                json!([])
            } else {
                json!([{"range":range(document,0,document.utf16(document.bytes)),"newText":formatted}])
            });
        }
        let p = object(params, "position")?;
        let line = integer(p, "line")?;
        let character = integer(p, "character")?;
        let (Ok(line), Ok(character)) = (usize::try_from(line), usize::try_from(character)) else {
            return Err(invalid("Position outside document"));
        };
        let offset = document.offset(line, character).map_err(invalid)?;
        if method == "textDocument/completion" {
            let prefix = document.prefix(offset);
            let mut items = vec![];
            let mut names = BTreeSet::new();
            for binding in document.visible(offset) {
                if binding.name.starts_with(&prefix) {
                    items.push(json!({"label":binding.name,"kind":if binding.syntax {14}else{6},"detail":"local lexical binding"}));
                    names.insert(binding.name.clone());
                }
            }
            for entry in self.api.entries.values() {
                if entry.name.starts_with(&prefix) && !names.contains(&entry.name) {
                    items.push(json!({"label":entry.name,"kind":if entry.kinds.contains("syntax"){14}else{3},"detail":entry.libraries.iter().cloned().collect::<Vec<_>>().join(", "),"documentation":{"kind":"markdown","value":entry.markdown()}}));
                }
            }
            return Ok(json!({"isIncomplete":false,"items":items}));
        }
        let Some(reference) = document.reference(offset) else {
            return Ok(Value::Null);
        };
        if method == "textDocument/definition" {
            return Ok(reference.target.map_or(Value::Null,|i| { let span=&document.declarations[i].declaration; json!({"uri":uri,"range":range(document,document.utf16(span.start_byte),document.utf16(span.end_byte))}) }));
        }
        let name = &reference.name;
        let content = if reference.target.is_some() {
            format!("`{name}`\n\nlocal lexical binding")
        } else if let Some(entry) = self.api.entries.get(name) {
            entry.markdown()
        } else {
            return Ok(Value::Null);
        };
        Ok(
            json!({"contents":{"kind":"markdown","value":content},"range":range(document,document.utf16(reference.span.start_byte),document.utf16(reference.span.end_byte))}),
        )
    }
    fn publish(&mut self, uri: &str) -> io::Result<()> {
        let mut params = json!({"uri":uri,"diagnostics":[]});
        if let Some(document) = self.documents.get(uri) {
            params["version"] = json!(document.version);
            params["diagnostics"]=Value::Array(document.diagnostics.iter().map(|d| {
                let mut data=json!({"version":d.version});
                if let Some(hash)=&d.source_sha256 {data["sourceSha256"]=json!(hash);} else {data["sourceEncodingInvalid"]=json!(true);}
                json!({"range":{"start":position(d.start),"end":position(d.end)},"severity":1,"source":"parrot-scheme-rust-reader","code":d.code,"message":d.message,"data":data})
            }).collect());
        }
        self.notice("textDocument/publishDiagnostics", params)
    }
    fn rejected_document(&mut self, method: &str, message: &Value, reason: &str) -> io::Result<()> {
        if !matches!(method, "textDocument/didOpen" | "textDocument/didChange") {
            return Ok(());
        }
        if let Some(uri) = message
            .pointer("/params/textDocument/uri")
            .and_then(Value::as_str)
        {
            self.documents.remove(uri);
            self.publish(uri)?;
        }
        self.notice("window/logMessage", json!({"type":1,"message":reason}))
    }
    fn notice(&mut self, method: &str, params: Value) -> io::Result<()> {
        json_io::write(
            &mut self.output,
            &json!({"jsonrpc":"2.0","method":method,"params":params}),
        )
    }
    fn result(&mut self, id: Value, value: Value) -> io::Result<()> {
        json_io::write(
            &mut self.output,
            &json!({"jsonrpc":"2.0","id":id,"result":value}),
        )
    }
    fn error(&mut self, id: Value, code: i32, text: &str) -> io::Result<()> {
        json_io::write(
            &mut self.output,
            &json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":text}}),
        )
    }
}
