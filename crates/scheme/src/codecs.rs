use crate::{
    Error, ErrorKind, Result,
    heap::{Object, Value},
    primitives::Action,
    vm::{Bundle, Vm},
};
use alloc::{vec, vec::Vec};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Codec {
    Latin1,
    Utf8,
    Utf16,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Eol {
    None,
    Lf,
    Cr,
    CrLf,
    Nel,
    CrNel,
    Ls,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mode {
    Ignore,
    Raise,
    Replace,
}
#[derive(Clone, Debug)]
pub(crate) struct Transcoder {
    pub codec: Value,
    pub kind: Codec,
    pub eol: Eol,
    pub mode: Mode,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Decoder {
    started: bool,
    little: bool,
    pending: Option<u32>,
    cr: bool,
}
pub(crate) enum Step {
    Unit(u32),
    End,
    Need,
}
pub(crate) const BAD: u32 = 0x110000;
pub(crate) const NAMES: &[&str] = &[
    "latin-1-codec",
    "utf-8-codec",
    "utf-16-codec",
    "native-transcoder",
    "native-eol-style",
    "make-transcoder",
    "transcoder-codec",
    "transcoder-eol-style",
    "transcoder-error-handling-mode",
    "bytevector->string",
    "string->bytevector",
];
fn fail(s: &str) -> Error {
    Error::new(ErrorKind::Assertion, s)
}
pub(crate) fn initialize(vm: &mut Vm) -> Result<()> {
    for c in [Codec::Latin1, Codec::Utf8, Codec::Utf16] {
        vm.codecs.push(vm.heap.alloc(Object::Codec(c))?);
    }
    vm.native_transcoder = vm.heap.alloc(Object::Transcoder(Transcoder {
        codec: vm.codecs[1].clone(),
        kind: Codec::Utf8,
        eol: Eol::Lf,
        mode: Mode::Replace,
    }))?;
    Ok(())
}
pub(crate) fn transcoder(vm: &Vm, v: &Value) -> Result<Transcoder> {
    match vm.heap.get(v) {
        Ok(Object::Transcoder(tx)) => Ok(tx.clone()),
        _ => Err(fail("Expected transcoder")),
    }
}
fn symbol(v: &Value) -> Result<&str> {
    if let Value::Symbol(s) = v {
        Ok(s)
    } else {
        Err(fail("Expected transcoder option"))
    }
}
fn eol_name(e: Eol) -> &'static str {
    match e {
        Eol::None => "none",
        Eol::Lf => "lf",
        Eol::Cr => "cr",
        Eol::CrLf => "crlf",
        Eol::Nel => "nel",
        Eol::CrNel => "crnel",
        Eol::Ls => "ls",
    }
}
fn mode_name(e: Mode) -> &'static str {
    match e {
        Mode::Ignore => "ignore",
        Mode::Raise => "raise",
        Mode::Replace => "replace",
    }
}
fn raw(bytes: &[u32], at: &mut usize, tx: &Transcoder, d: &mut Decoder, eof: bool) -> Step {
    loop {
        if *at >= bytes.len() {
            return if eof { Step::End } else { Step::Need };
        }
        let first = !d.started;
        let cp = match tx.kind {
            Codec::Latin1 => {
                let c = bytes[*at];
                *at += 1;
                c
            }
            Codec::Utf16 => {
                if first && bytes.len() - *at >= 2 {
                    let a = bytes[*at];
                    let b = bytes[*at + 1];
                    if (a == 0xfe && b == 0xff) || (a == 0xff && b == 0xfe) {
                        d.little = a == 0xff;
                        *at += 2;
                        d.started = true;
                        if *at == bytes.len() {
                            return if eof { Step::End } else { Step::Need };
                        }
                    }
                }
                if bytes.len() - *at < 2 {
                    if !eof {
                        return Step::Need;
                    }
                    *at = bytes.len();
                    BAD
                } else {
                    let unit = |i: usize| {
                        if d.little {
                            bytes[i] | bytes[i + 1] << 8
                        } else {
                            bytes[i] << 8 | bytes[i + 1]
                        }
                    };
                    let a = unit(*at);
                    *at += 2;
                    if (0xd800..=0xdbff).contains(&a) {
                        if !eof && bytes.len() - *at < 2 {
                            *at -= 2;
                            return Step::Need;
                        }
                        if bytes.len() - *at >= 2 {
                            let b = unit(*at);
                            if (0xdc00..=0xdfff).contains(&b) {
                                *at += 2;
                                0x10000 + ((a - 0xd800) << 10) + b - 0xdc00
                            } else {
                                BAD
                            }
                        } else {
                            BAD
                        }
                    } else if (0xdc00..=0xdfff).contains(&a) {
                        BAD
                    } else {
                        a
                    }
                }
            }
            Codec::Utf8 => {
                let start = *at;
                let a = bytes[start];
                *at += 1;
                let width = match a {
                    0..=0x7f => 1,
                    0xc2..=0xdf => 2,
                    0xe0..=0xef => 3,
                    0xf0..=0xf4 => 4,
                    _ => 0,
                };
                if width == 1 {
                    a
                } else if width == 0 {
                    BAD
                } else {
                    let mut cp = a & (0x7f >> width);
                    let mut valid = true;
                    for i in 1..width {
                        let Some(&b) = bytes.get(start + i) else {
                            if !eof {
                                *at = start;
                                return Step::Need;
                            }
                            valid = false;
                            break;
                        };
                        if !(0x80..=0xbf).contains(&b)
                            || i == 1
                                && ((a == 0xe0 && b < 0xa0)
                                    || (a == 0xed && b > 0x9f)
                                    || (a == 0xf0 && b < 0x90)
                                    || (a == 0xf4 && b > 0x8f))
                        {
                            valid = false;
                            break;
                        }
                        *at += 1;
                        cp = (cp << 6) | (b & 63);
                    }
                    if valid && char::from_u32(cp).is_some() {
                        cp
                    } else {
                        BAD
                    }
                }
            }
        };
        d.started = true;
        if cp == BAD {
            match tx.mode {
                Mode::Ignore => continue,
                Mode::Replace => return Step::Unit(0xfffd),
                Mode::Raise => return Step::Unit(BAD),
            }
        }
        if first && cp == 0xfeff && tx.kind == Codec::Utf8 {
            continue;
        }
        return Step::Unit(cp);
    }
}
pub(crate) fn next(bytes: &[u32], at: &mut usize, tx: &Transcoder, d: &mut Decoder) -> Option<u32> {
    match next_stream(bytes, at, tx, d, true) {
        Step::Unit(c) => Some(c),
        Step::End => None,
        Step::Need => unreachable!("complete byte source"),
    }
}
pub(crate) fn next_stream(
    bytes: &[u32],
    at: &mut usize,
    tx: &Transcoder,
    d: &mut Decoder,
    eof: bool,
) -> Step {
    if d.cr {
        let after = raw(bytes, at, tx, d, eof);
        if matches!(after, Step::Need) {
            return Step::Need;
        }
        d.cr = false;
        if let Step::Unit(c) = after {
            if !matches!(c, 10 | 0x85) {
                d.pending = Some(c);
            }
        }
        return Step::Unit(10);
    }
    let cp = match d
        .pending
        .take()
        .map(Step::Unit)
        .unwrap_or_else(|| raw(bytes, at, tx, d, eof))
    {
        Step::Unit(c) => c,
        other => return other,
    };
    if tx.eol == Eol::None {
        return Step::Unit(cp);
    }
    match cp {
        13 => {
            d.cr = true;
            next_stream(bytes, at, tx, d, eof)
        }
        0x85 | 0x2028 => Step::Unit(10),
        _ => Step::Unit(cp),
    }
}
pub(crate) fn encode(
    cp: u32,
    tx: &Transcoder,
    first: &mut bool,
) -> core::result::Result<Vec<u32>, u32> {
    let text: &[u32] = if cp == 10 {
        match tx.eol {
            Eol::Cr => &[13],
            Eol::CrLf => &[13, 10],
            Eol::Nel => &[0x85],
            Eol::CrNel => &[13, 0x85],
            Eol::Ls => &[0x2028],
            _ => &[10],
        }
    } else {
        core::slice::from_ref(&cp)
    };
    let mut out = Vec::new();
    if tx.kind == Codec::Utf16 && *first {
        out.extend_from_slice(&[0xfe, 0xff]);
    }
    for &c in text {
        match tx.kind {
            Codec::Latin1 => {
                if c <= 255 {
                    out.push(c);
                } else {
                    match tx.mode {
                        Mode::Ignore => continue,
                        Mode::Replace => out.push(63),
                        Mode::Raise => return Err(cp),
                    }
                }
            }
            Codec::Utf8 => {
                let mut buf = [0; 4];
                out.extend(
                    char::from_u32(c)
                        .expect("encoder scalar")
                        .encode_utf8(&mut buf)
                        .as_bytes()
                        .iter()
                        .map(|b| u32::from(*b)),
                );
            }
            Codec::Utf16 => {
                let mut buf = [0; 2];
                for u in char::from_u32(c)
                    .expect("encoder scalar")
                    .encode_utf16(&mut buf)
                {
                    out.extend(u.to_be_bytes().map(u32::from));
                }
            }
        }
    }
    if !out.is_empty() {
        *first = false;
    }
    Ok(out)
}
pub(crate) fn call(vm: &mut Vm, name: &str, a: Bundle) -> Result<Action> {
    let (min, max) = match name {
        "make-transcoder" => (1, 3),
        "bytevector->string" | "string->bytevector" => (2, 2),
        n if n.starts_with("transcoder-") => (1, 1),
        _ => (0, 0),
    };
    if a.len() < min || a.len() > max {
        return Err(Error::new(
            ErrorKind::Arity,
            "Codec argument count mismatch",
        ));
    }
    let value = match name {
        "latin-1-codec" => vm.codecs[0].clone(),
        "utf-8-codec" => vm.codecs[1].clone(),
        "utf-16-codec" => vm.codecs[2].clone(),
        "native-transcoder" => vm.native_transcoder.clone(),
        "native-eol-style" => Value::Symbol("lf".into()),
        "make-transcoder" => {
            let kind = match vm.heap.get(&a[0]) {
                Ok(Object::Codec(c)) => *c,
                _ => return Err(fail("Expected codec")),
            };
            let eol = match a.get(1).map(symbol).transpose()?.unwrap_or("lf") {
                "none" => Eol::None,
                "lf" => Eol::Lf,
                "cr" => Eol::Cr,
                "crlf" => Eol::CrLf,
                "nel" => Eol::Nel,
                "crnel" => Eol::CrNel,
                "ls" => Eol::Ls,
                _ => return Err(fail("Invalid EOL style")),
            };
            let mode = match a.get(2).map(symbol).transpose()?.unwrap_or("replace") {
                "ignore" => Mode::Ignore,
                "raise" => Mode::Raise,
                "replace" => Mode::Replace,
                _ => return Err(fail("Invalid encoding error mode")),
            };
            vm.heap.alloc(Object::Transcoder(Transcoder {
                codec: a[0].clone(),
                kind,
                eol,
                mode,
            }))?
        }
        "transcoder-codec" => transcoder(vm, &a[0])?.codec,
        "transcoder-eol-style" => Value::Symbol(eol_name(transcoder(vm, &a[0])?.eol).into()),
        "transcoder-error-handling-mode" => {
            Value::Symbol(mode_name(transcoder(vm, &a[0])?.mode).into())
        }
        "bytevector->string" => {
            let bytes = match vm.heap.get(&a[0]) {
                Ok(Object::Bytevector(b, _)) => b.iter().map(|b| u32::from(*b)).collect::<Vec<_>>(),
                _ => return Err(fail("Expected bytevector")),
            };
            let tx = transcoder(vm, &a[1])?;
            let mut at = 0;
            let mut d = Decoder::default();
            let mut out = Vec::new();
            while let Some(cp) = next(&bytes, &mut at, &tx, &mut d) {
                if cp == BAD {
                    return crate::ports::io_failure(
                        vm,
                        Value::Boolean(false),
                        "&i/o-decoding",
                        vec![],
                        false,
                    );
                }
                if out.len() >= vm.limits.heap_bytes / 4 {
                    return Err(Error::new(
                        ErrorKind::Resource,
                        "Decoded text exceeds heap limit",
                    ));
                }
                out.push(char::from_u32(cp).expect("decoder scalar"));
            }
            vm.heap.alloc(Object::String(out, true))?
        }
        "string->bytevector" => {
            let text = match vm.heap.get(&a[0]) {
                Ok(Object::String(s, _)) => s.clone(),
                _ => return Err(fail("Expected string")),
            };
            let tx = transcoder(vm, &a[1])?;
            let mut first = true;
            let mut out = Vec::new();
            for c in text {
                match encode(c as u32, &tx, &mut first) {
                    Ok(b) => {
                        if b.len() > vm.limits.heap_bytes.saturating_sub(out.len()) {
                            return Err(Error::new(
                                ErrorKind::Resource,
                                "Encoded bytes exceed heap limit",
                            ));
                        }
                        out.extend(b.iter().map(|b| *b as u8));
                    }
                    Err(_) => {
                        return crate::ports::io_failure(
                            vm,
                            Value::Boolean(false),
                            "&i/o-encoding",
                            vec![Value::Character(c)],
                            false,
                        );
                    }
                }
            }
            vm.heap.alloc(Object::Bytevector(out, true))?
        }
        _ => return Err(Error::new(ErrorKind::State, "Unknown codec procedure")),
    };
    Ok(Action::Return(vec![value]))
}
