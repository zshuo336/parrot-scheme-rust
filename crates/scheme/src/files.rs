use crate::{
    Error, ErrorKind, Number, Result,
    heap::{Object, Value},
    primitives::Action,
    vm::Vm,
};
#[cfg(feature = "std")]
use alloc::string::ToString;
use alloc::{boxed::Box, collections::BTreeMap, string::String, sync::Arc, vec, vec::Vec};
use num_traits::ToPrimitive;

#[derive(Clone, Copy, Debug)]
pub struct FileOptions {
    pub input: bool,
    pub output: bool,
    pub no_create: bool,
    pub no_fail: bool,
    pub no_truncate: bool,
}
#[derive(Clone, Copy, Debug)]
pub enum FileErrorKind {
    NotFound,
    AlreadyExists,
    Protection,
    Filename,
    Read,
    Write,
}
#[derive(Debug)]
pub struct FileError {
    pub kind: FileErrorKind,
    pub message: String,
}
pub type FileResult<T> = core::result::Result<T, FileError>;
/// 设备宿主可提供闪存、VFS 或其他字节存储；句柄由求值会话拥有。
pub trait FileHandle: Send {
    fn read(&mut self, data: &mut [u8]) -> FileResult<usize>;
    fn write(&mut self, data: &[u8]) -> FileResult<usize>;
    fn position(&mut self) -> FileResult<u64>;
    fn seek(&mut self, position: u64) -> FileResult<()>;
}
pub trait FileSystem: Send + Sync {
    fn open(&self, filename: &str, options: FileOptions) -> FileResult<Box<dyn FileHandle>>;
    fn exists(&self, filename: &str) -> FileResult<bool>;
    fn delete(&self, filename: &str) -> FileResult<()>;
}
#[cfg(feature = "std")]
#[derive(Default)]
pub struct OsFileSystem;
#[cfg(feature = "std")]
fn os_error(error: std::io::Error) -> FileError {
    let kind = match error.kind() {
        std::io::ErrorKind::NotFound => FileErrorKind::NotFound,
        std::io::ErrorKind::AlreadyExists => FileErrorKind::AlreadyExists,
        std::io::ErrorKind::PermissionDenied => FileErrorKind::Protection,
        _ => FileErrorKind::Filename,
    };
    FileError {
        kind,
        message: error.to_string(),
    }
}
#[cfg(feature = "std")]
impl FileHandle for std::fs::File {
    fn read(&mut self, data: &mut [u8]) -> FileResult<usize> {
        std::io::Read::read(self, data).map_err(os_error)
    }
    fn write(&mut self, data: &[u8]) -> FileResult<usize> {
        std::io::Write::write(self, data).map_err(os_error)
    }
    fn position(&mut self) -> FileResult<u64> {
        std::io::Seek::stream_position(self).map_err(os_error)
    }
    fn seek(&mut self, position: u64) -> FileResult<()> {
        std::io::Seek::seek(self, std::io::SeekFrom::Start(position))
            .map(|_| ())
            .map_err(os_error)
    }
}
#[cfg(feature = "std")]
impl FileSystem for OsFileSystem {
    fn open(&self, filename: &str, options: FileOptions) -> FileResult<Box<dyn FileHandle>> {
        let mut flags = std::fs::OpenOptions::new();
        flags.read(options.input).write(options.output);
        if options.output {
            flags.truncate(!options.no_truncate);
            if !options.no_create {
                if options.no_fail {
                    flags.create(true);
                } else {
                    flags.create_new(true);
                }
            }
        }
        flags
            .open(filename)
            .map(|f| Box::new(f) as Box<dyn FileHandle>)
            .map_err(os_error)
    }
    fn exists(&self, filename: &str) -> FileResult<bool> {
        match std::fs::metadata(filename) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(os_error(e)),
        }
    }
    fn delete(&self, filename: &str) -> FileResult<()> {
        std::fs::remove_file(filename).map_err(os_error)
    }
}
struct Entry {
    handle: Box<dyn FileHandle>,
    port: Value,
}
pub(crate) struct Session {
    pub filesystem: Option<Arc<dyn FileSystem>>,
    handles: BTreeMap<usize, Entry>,
    serial: usize,
}
impl Default for Session {
    fn default() -> Self {
        Self {
            #[cfg(feature = "std")]
            filesystem: Some(Arc::new(OsFileSystem)),
            #[cfg(not(feature = "std"))]
            filesystem: None,
            handles: BTreeMap::new(),
            serial: 0,
        }
    }
}
impl Session {
    pub fn close(&mut self) {
        self.handles.clear();
    }
    pub fn roots(&self, out: &mut Vec<Value>) {
        for entry in self.handles.values() {
            out.push(entry.port.clone());
        }
    }
}
pub(crate) const NAMES: &[&str] = &["file-exists?", "delete-file"];
pub(crate) const INTERNAL: &[&str] = &[
    "%file-open",
    "%file-read",
    "%file-write",
    "%file-position",
    "%file-seek",
    "%file-close",
    "%file-associate",
    "%current-port-set!",
];
fn assertion(message: &str) -> Error {
    Error::new(ErrorKind::Assertion, message)
}
fn path(vm: &Vm, value: &Value) -> Result<String> {
    match vm.heap.get(value) {
        Ok(Object::String(chars, _)) => Ok(chars.iter().collect()),
        _ => Err(assertion("Expected filename string")),
    }
}
fn failure(vm: &mut Vm, filename: Value, error: FileError) -> Result<Action> {
    let kind = match error.kind {
        FileErrorKind::NotFound => "&i/o-file-does-not-exist",
        FileErrorKind::AlreadyExists => "&i/o-file-already-exists",
        FileErrorKind::Protection => "&i/o-file-protection",
        _ => "&i/o-filename",
    };
    let condition = vm.condition(kind, vec![filename])?;
    let message = vm
        .heap
        .alloc(Object::String(error.message.chars().collect(), false))?;
    let message = vm.condition("&message", vec![message])?;
    Ok(Action::Raise(
        vm.heap.alloc(Object::Condition(vec![condition, message]))?,
        false,
    ))
}
fn unavailable() -> Error {
    Error::new(
        ErrorKind::Unsupported,
        "Filesystem capability is unavailable",
    )
}
pub(crate) fn call(vm: &mut Vm, name: &str, args: Vec<Value>) -> Result<Action> {
    let expected = match name {
        "%file-open" => 5,
        "%file-read" | "%file-write" => 4,
        "%file-associate" | "%file-seek" | "%current-port-set!" => 2,
        _ => 1,
    };
    if args.len() != expected {
        return Err(Error::new(
            ErrorKind::Arity,
            "File operation argument count mismatch",
        ));
    }
    if name == "%current-port-set!" {
        let index = vm.number(&args[0])?.as_index(2)?;
        let port = crate::ports::port(vm, &args[1])?;
        if port.closed
            || !port.textual
            || if index == 0 {
                !port.input
            } else {
                !port.output
            }
        {
            return Err(assertion("Invalid current port"));
        }
        vm.current_ports[index] = args[1].clone();
        return Ok(Action::Return(vec![Value::Unspecified]));
    }
    if matches!(name, "%file-open" | "file-exists?" | "delete-file") {
        let filename = path(vm, &args[0])?;
        if filename.contains('\0') {
            return failure(
                vm,
                args[0].clone(),
                FileError {
                    kind: FileErrorKind::Filename,
                    message: "Invalid filename".into(),
                },
            );
        }
        if name != "%file-open" {
            let fs = vm.files.filesystem.as_ref().ok_or_else(unavailable)?;
            let result = if name == "file-exists?" {
                fs.exists(&filename).map(Value::Boolean)
            } else {
                fs.delete(&filename).map(|_| Value::Unspecified)
            };
            return match result {
                Ok(v) => Ok(Action::Return(vec![v])),
                Err(e) => failure(vm, args[0].clone(), e),
            };
        }
        let direction = vm.number(&args[1])?.as_index(2)?;
        let mut options = FileOptions {
            input: direction != 1,
            output: direction != 0,
            no_create: false,
            no_fail: false,
            no_truncate: false,
        };
        let Object::Enumeration { universe, members } = vm.heap.get(&args[2])? else {
            return Err(assertion("Expected file options"));
        };
        let Object::Vector(names, _) = vm.heap.get(universe)? else {
            return Err(assertion("Invalid file options universe"));
        };
        if names
            != &[
                Value::Symbol("no-create".into()),
                Value::Symbol("no-fail".into()),
                Value::Symbol("no-truncate".into()),
            ]
        {
            return Err(assertion("Expected file options universe"));
        }
        options.no_create = members[0];
        options.no_fail = members[1];
        options.no_truncate = members[2];
        if !matches!(&args[3], Value::Symbol(s) if matches!(s.as_str(), "none" | "line" | "block"))
        {
            return Err(assertion("Expected buffer mode"));
        }
        if args[4] != Value::Boolean(false) {
            crate::codecs::transcoder(vm, &args[4])?;
        }
        if vm.files.handles.len() >= 256 {
            return Err(Error::new(
                ErrorKind::Resource,
                "Open file port limit exceeded",
            ));
        }
        let fs = vm.files.filesystem.as_ref().ok_or_else(unavailable)?;
        let handle = match fs.open(&filename, options) {
            Ok(handle) => handle,
            Err(e) => return failure(vm, args[0].clone(), e),
        };
        let id = vm.files.serial;
        vm.files.serial = id
            .checked_add(1)
            .ok_or_else(|| Error::new(ErrorKind::Resource, "File handle identity exhausted"))?;
        vm.files.handles.insert(
            id,
            Entry {
                handle,
                port: Value::Unspecified,
            },
        );
        let id = vm.num(Number::Exact(num_rational::BigRational::from_integer(
            id.into(),
        )))?;
        return Ok(Action::Return(vec![id]));
    }
    let requested_port = if let Ok(Object::Port(port)) = vm.heap.get(&args[0]) {
        Some((
            args[0].clone(),
            port.file.ok_or_else(|| assertion("Expected file port"))?,
        ))
    } else {
        None
    };
    let id = match &requested_port {
        Some((_, id)) => *id,
        None => vm.number(&args[0])?.as_index(usize::MAX)?,
    };
    if name == "%file-close" {
        vm.files.handles.remove(&id);
        return Ok(Action::Return(vec![Value::Unspecified]));
    }
    if name == "%file-associate" {
        let mut port = crate::ports::port(vm, &args[1])?;
        port.file = Some(id);
        crate::ports::store(vm, &args[1], port)?;
        vm.files
            .handles
            .get_mut(&id)
            .ok_or_else(|| assertion("Closed file handle"))?
            .port = args[1].clone();
        return Ok(Action::Return(vec![Value::Unspecified]));
    }
    if !vm.files.handles.contains_key(&id) {
        if let Some((port, _)) = requested_port {
            return crate::ports::io_failure(
                vm,
                port,
                if name == "%file-read" {
                    "&i/o-read"
                } else {
                    "&i/o-write"
                },
                vec![],
                false,
            );
        }
        return Err(Error::new(ErrorKind::Io, "Retired file handle"));
    }
    let position = if name == "%file-seek" {
        let position = vm.number(&args[1])?.as_integer()?;
        if position.sign() == num_bigint::Sign::Minus {
            return Err(assertion("Port position must be nonnegative"));
        }
        match position.to_u64().filter(|n| *n <= i64::MAX as u64) {
            Some(n) => n,
            None => {
                let port = vm
                    .files
                    .handles
                    .get(&id)
                    .ok_or_else(|| assertion("Closed file handle"))?
                    .port
                    .clone();
                return crate::ports::io_failure(
                    vm,
                    port,
                    "&i/o-invalid-position",
                    vec![args[1].clone()],
                    false,
                );
            }
        }
    } else {
        0
    };
    let buffer = if matches!(name, "%file-read" | "%file-write") {
        match vm.heap.get(&args[1])? {
            Object::Bytevector(bytes, mutable) if name == "%file-write" || *mutable => {
                Some(bytes.clone())
            }
            _ => return Err(assertion("Expected file bytevector buffer")),
        }
    } else {
        None
    };
    let (start, count) = if let Some(buffer) = &buffer {
        let start = vm.number(&args[2])?.as_index(buffer.len())?;
        (start, vm.number(&args[3])?.as_index(buffer.len() - start)?)
    } else {
        (0, 0)
    };
    vm.charge(count as u64)?;
    let entry = vm
        .files
        .handles
        .get_mut(&id)
        .ok_or_else(|| assertion("Closed file handle"))?;
    let mut buffer = buffer.unwrap_or_default();
    let result = match name {
        "%file-read" => entry
            .handle
            .read(&mut buffer[start..start + count])
            .map(|n| n as u64),
        "%file-write" => entry
            .handle
            .write(&buffer[start..start + count])
            .map(|n| n as u64),
        "%file-position" => entry.handle.position(),
        "%file-seek" => entry.handle.seek(position).map(|_| 0),
        _ => return Err(Error::new(ErrorKind::State, "Unknown file operation")),
    };
    let n = match result {
        Ok(n) => n,
        Err(_) => {
            let port = entry.port.clone();
            return crate::ports::io_failure(
                vm,
                port,
                if name == "%file-write" {
                    "&i/o-write"
                } else {
                    "&i/o-read"
                },
                vec![],
                false,
            );
        }
    };
    if matches!(name, "%file-read" | "%file-write") && n > count as u64 {
        return Err(assertion("File callback exceeded supplied buffer"));
    }
    if name == "%file-read" {
        vm.heap
            .replace(&args[1], Object::Bytevector(buffer, true))?;
    }
    let result = if name == "%file-seek" {
        Value::Unspecified
    } else {
        vm.num(Number::Exact(num_rational::BigRational::from_integer(
            n.into(),
        )))?
    };
    Ok(Action::Return(vec![result]))
}
