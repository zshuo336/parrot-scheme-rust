use serde::{
    Deserialize,
    de::{Error as _, MapAccess, SeqAccess, Visitor},
};
use serde_json::{Map, Value, value::RawValue};
use std::{
    fmt,
    io::{self, Read, Write},
};

pub const MAX_FRAME: usize = 4_194_304;
#[derive(Debug)]
pub enum FrameError {
    Io(io::Error),
    Parse(String),
}
impl fmt::Display for FrameError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => error.fmt(out),
            Self::Parse(error) => write!(out, "Invalid JSON message: {error}"),
        }
    }
}
impl std::error::Error for FrameError {}
impl From<io::Error> for FrameError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// 借用原始子树以校验重复字段和深度，同时保留任意精度JSON数值。
pub fn parse(text: &str) -> io::Result<Value> {
    fn value(text: &str, depth: usize) -> serde_json::Result<Value> {
        if depth > 128 {
            return Err(serde_json::Error::custom("JSON depth exceeded"));
        }
        struct Object(usize);
        impl<'de> Visitor<'de> for Object {
            type Value = Value;
            fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
                out.write_str("JSON object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
                let mut object = Map::new();
                while let Some(key) = access.next_key::<String>()? {
                    if object.contains_key(&key) {
                        return Err(A::Error::custom("Duplicate JSON member"));
                    }
                    let raw = access.next_value::<&RawValue>()?;
                    object.insert(key, value(raw.get(), self.0 + 1).map_err(A::Error::custom)?);
                }
                Ok(Value::Object(object))
            }
        }
        struct Array(usize);
        impl<'de> Visitor<'de> for Array {
            type Value = Value;
            fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
                out.write_str("JSON array")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
                let mut array = Vec::new();
                while let Some(raw) = access.next_element::<&RawValue>()? {
                    array.push(value(raw.get(), self.0 + 1).map_err(A::Error::custom)?);
                }
                Ok(Value::Array(array))
            }
        }
        let mut reader = serde_json::Deserializer::from_str(text);
        reader.disable_recursion_limit();
        let result = match text.trim_start().as_bytes().first() {
            Some(b'{') => serde::Deserializer::deserialize_map(&mut reader, Object(depth))?,
            Some(b'[') => serde::Deserializer::deserialize_seq(&mut reader, Array(depth))?,
            _ => Value::deserialize(&mut reader)?,
        };
        reader.end()?;
        Ok(result)
    }
    value(text, 0).map_err(|error| invalid(&error.to_string()))
}

/// 帧边界错误不能恢复；完整读取帧后的JSON错误允许处理下一帧。
pub fn read(input: &mut impl Read) -> Result<Option<Value>, FrameError> {
    let mut header = Vec::new();
    let mut state = 0;
    while state != 4 {
        let mut byte = [0];
        let count = input.read(&mut byte)?;
        if count == 0 {
            return if header.is_empty() {
                Ok(None)
            } else {
                Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Truncated LSP header").into())
            };
        }
        let b = byte[0];
        if b > 127 || header.len() >= 8192 {
            return Err(invalid("Invalid or oversized LSP header").into());
        }
        header.push(b);
        state = if state == 0 || state == 2 {
            if b == b'\r' { state + 1 } else { 0 }
        } else if b == b'\n' {
            state + 1
        } else {
            0
        };
    }
    let mut length = None;
    let header = std::str::from_utf8(&header).unwrap();
    for line in header[..header.len() - 4].split("\r\n") {
        let (key, value) = line
            .split_once(':')
            .filter(|(key, _)| !key.is_empty())
            .ok_or_else(|| invalid("Invalid LSP header"))?;
        if key.eq_ignore_ascii_case("Content-Length") {
            if length.is_some() {
                return Err(invalid("Duplicate Content-Length").into());
            }
            let value = value.trim_matches(|c: char| c <= '\u{20}');
            if value.is_empty() || value.len() > 7 || !value.bytes().all(|b| b.is_ascii_digit()) {
                return Err(invalid("Invalid Content-Length").into());
            }
            length = Some(
                value
                    .parse::<usize>()
                    .map_err(|_| invalid("Invalid Content-Length"))?,
            );
        }
    }
    let length = length
        .filter(|n| (1..=MAX_FRAME).contains(n))
        .ok_or_else(|| invalid("LSP frame size exceeded"))?;
    let mut bytes = vec![0; length];
    input.read_exact(&mut bytes)?;
    let text = std::str::from_utf8(&bytes).map_err(|error| FrameError::Parse(error.to_string()))?;
    parse(text)
        .map(Some)
        .map_err(|error| FrameError::Parse(error.to_string()))
}
pub fn write(output: &mut impl Write, message: &Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(message)?;
    write!(output, "Content-Length: {}\r\n\r\n", bytes.len())?;
    output.write_all(&bytes)?;
    output.flush()
}
