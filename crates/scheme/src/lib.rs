#![cfg_attr(not(feature = "std"), no_std)]
#![forbid(unsafe_code)]
//! Rust 原生 Scheme 语言运行时。当前实现范围和剩余标准能力见 docs/PLAN.md。
extern crate alloc;

mod bytevectors;
mod cancellation;
mod codecs;
mod compiler;
mod complex;
mod conditions;
mod custom_ports;
#[cfg(feature = "std")]
mod engine;
mod enumerations;
mod error;
mod evaluation;
#[cfg(feature = "std")]
mod executor;
mod files;
mod flonums;
mod hashtables;
mod heap;
mod host_io;
mod integers;
#[cfg(feature = "std")]
mod interrupt;
mod libraries;
mod native;
mod number;
mod numeric;
#[cfg(feature = "std")]
mod pending;
mod ports;
mod primitives;
mod programs;
mod promises;
mod reader;
mod records;
mod references;
mod source;
mod standard_libraries;
mod stdlib;
mod syntax;
mod unicode;
mod values;
mod vm;

pub use cancellation::Cancellation;
#[cfg(feature = "std")]
pub use engine::{Engine, EngineConfig, Fiber, FiberState, Interaction};
pub use error::{Error, ErrorKind, Result};
#[cfg(feature = "std")]
pub use executor::{AwaitError, Enrollment, Execution, ExecutionScope, SchemeExecutor};
#[cfg(feature = "std")]
pub use files::OsFileSystem;
pub use files::{FileError, FileErrorKind, FileHandle, FileOptions, FileResult, FileSystem};
pub use host_io::{HostIo, HostIoResult, HostStream};
#[cfg(feature = "std")]
pub use interrupt::ThreadInterrupt;
pub use native::{NativeContext, NativeFunction, NativeLibrary};
pub use number::Number;
#[cfg(feature = "std")]
pub use pending::{Clock, FatalPanic, HostOutcome, PendingState, PendingToken};
pub use reader::{
    Datum, DatumInput, DatumReader, LocatedDatum, StreamDatumReader, read, read_with_cancellation,
};
pub use references::{HostReference, HostType};
pub use source::{SourceIdentity, SourceSpan, SourceText};
pub use values::{Root, ValueKind};
pub use vm::{
    DebugEvent, DebugFrame, DebugMode, DebugSnapshot, DebugTrace, Debugger, Evaluation, Limits,
    RunState, Statistics, Vm,
};
