use crate::{
    Datum, Error, ErrorKind, Number, Result,
    compiler::{self, Function, Op},
    heap::{Heap, Object, Value},
    primitives, read,
};
use alloc::{
    boxed::Box,
    collections::{BTreeMap, BTreeSet},
    format,
    string::String,
    vec,
    vec::Vec,
};
#[path = "debug.rs"]
mod debug;
pub use debug::{DebugEvent, DebugFrame, DebugMode, DebugSnapshot, DebugTrace, Debugger};

/// 资源上限不改变语言数值或控制语义；超限返回 resource。
#[derive(Clone, Debug)]
pub struct Limits {
    pub source_bytes: usize,
    pub syntax_depth: usize,
    pub syntax_nodes: usize,
    pub number_bits: u64,
    pub code_instructions: usize,
    pub heap_objects: usize,
    pub heap_bytes: usize,
    pub frames: usize,
    pub stack_values: usize,
    pub instructions: u64,
    pub output_bytes: usize,
    pub gc_interval: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            source_bytes: 1 << 20,
            syntax_depth: 128,
            syntax_nodes: 100_000,
            number_bits: 65536,
            code_instructions: 1_000_000,
            heap_objects: 100_000,
            heap_bytes: 32 << 20,
            frames: 4096,
            stack_values: 100_000,
            instructions: 100_000_000,
            output_bytes: 1 << 20,
            gc_interval: 1024,
        }
    }
}
#[derive(Clone, Debug, Default)]
pub struct Statistics {
    pub instructions: u64,
    pub max_frames: usize,
    pub max_stack: usize,
    pub collections: usize,
    pub heap_objects: usize,
    pub heap_bytes: usize,
}
#[derive(Clone, Debug)]
pub struct Evaluation {
    pub values: Vec<String>,
    /// 包括 unspecified 在内的原始多值结果，持有期间自动保活。
    pub objects: Vec<crate::Root>,
    pub output: String,
    pub error_output: String,
    pub exit_status: Option<i32>,
    pub statistics: Statistics,
}
#[derive(Clone, Debug)]
pub enum RunState {
    Yielded,
    #[cfg(feature = "std")]
    Waiting {
        remaining: core::time::Duration,
    },
    Complete(Evaluation),
}

pub(crate) type Bundle = Vec<Value>;
#[derive(Clone, Debug)]
pub(crate) enum DynamicKind {
    Wind {
        before: Value,
        after: Value,
        handlers: Vec<Dynamic>,
    },
    Handler(Value),
}
#[derive(Clone, Debug)]
pub(crate) struct Dynamic {
    id: u64,
    kind: DynamicKind,
}
impl Dynamic {
    pub fn roots(&self, out: &mut Vec<Value>) {
        match &self.kind {
            DynamicKind::Wind {
                before,
                after,
                handlers,
            } => {
                out.push(before.clone());
                out.push(after.clone());
                for handler in handlers {
                    handler.roots(out);
                }
            }
            DynamicKind::Handler(handler) => out.push(handler.clone()),
        }
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Continuation {
    frames: Vec<Frame>,
    dynamic: Vec<Dynamic>,
    activation: u64,
}
struct Activation {
    continuation: Continuation,
    pending: Option<(Value, Bundle)>,
    result: Option<Bundle>,
    exit_status: Option<i32>,
    statistics: Statistics,
    cancelled: bool,
}
impl Continuation {
    pub fn roots(&self, out: &mut Vec<Value>) {
        for frame in &self.frames {
            frame.roots(out);
        }
        for context in &self.dynamic {
            context.roots(out);
        }
    }
    pub fn bytes(&self) -> usize {
        self.frames.iter().map(Frame::bytes).sum::<usize>()
            + self.dynamic.len() * core::mem::size_of::<Dynamic>()
    }
}
#[derive(Clone, Debug)]
pub(crate) enum Frame {
    Code {
        function: usize,
        ip: usize,
        env: Value,
        stack: Vec<Bundle>,
    },
    Receiver(Value),
    WindEnter(Dynamic, Value),
    WindExit(Dynamic),
    Preserve(Bundle),
    LibraryInitialized(usize),
    HandlerExit(u64),
    Raised {
        dynamic: Vec<Dynamic>,
        continuable: bool,
    },
    Transfer {
        target: Box<Continuation>,
        values: Bundle,
        entering: Option<Dynamic>,
    },
}
impl Frame {
    pub fn roots(&self, out: &mut Vec<Value>) {
        match self {
            Self::Code { env, stack, .. } => {
                out.push(env.clone());
                for b in stack {
                    out.extend_from_slice(b);
                }
            }
            Self::Receiver(v) => out.push(v.clone()),
            Self::WindEnter(context, thunk) => {
                context.roots(out);
                out.push(thunk.clone());
            }
            Self::WindExit(context) => context.roots(out),
            Self::Preserve(values) => out.extend_from_slice(values),
            Self::Raised { dynamic, .. } => {
                for context in dynamic {
                    context.roots(out);
                }
            }
            Self::Transfer {
                target,
                values,
                entering,
            } => {
                target.roots(out);
                out.extend_from_slice(values);
                if let Some(context) = entering {
                    context.roots(out);
                }
            }
            Self::HandlerExit(_) | Self::LibraryInitialized(_) => {}
        }
    }
    pub fn bytes(&self) -> usize {
        core::mem::size_of::<Self>()
            + match self {
                Self::Code { stack, .. } => stack
                    .iter()
                    .map(|b| {
                        b.len() * core::mem::size_of::<Value>() + core::mem::size_of::<Bundle>()
                    })
                    .sum(),
                Self::Preserve(values) => values.len() * core::mem::size_of::<Value>(),
                Self::Raised { dynamic, .. } => dynamic.len() * core::mem::size_of::<Dynamic>(),
                Self::Transfer { target, values, .. } => {
                    target.bytes() + values.len() * core::mem::size_of::<Value>()
                }
                _ => 0,
            }
    }
}
type Host = Box<dyn FnMut(&[Datum]) -> Result<Datum> + Send>;

/// 一个 VM 由一个线程/Actor 独占；通过 run_slice 主动让出调度。
pub struct Vm {
    pub(crate) expansion_retired: bool,
    pub(crate) raised_span: Option<crate::SourceSpan>,
    last_span: Option<crate::SourceSpan>,
    diagnostic_frame: Option<Frame>,
    pub(crate) debugger: Debugger,
    interactive: bool,
    source: Option<crate::SourceText>,
    #[cfg(feature = "std")]
    pub(crate) host_wait: Option<crate::PendingToken>,
    #[cfg(feature = "std")]
    pub(crate) clock: alloc::sync::Arc<dyn crate::Clock>,
    #[cfg(feature = "std")]
    pub(crate) operation_serial: u64,
    #[cfg(feature = "std")]
    pub(crate) operation_identity: crate::pending::Identity,
    #[cfg(feature = "std")]
    pub(crate) cleanup_failures: Vec<Error>,
    pub(crate) host_io: Option<alloc::sync::Arc<dyn crate::HostIo>>,
    pub(crate) capture_bytes: [Vec<u8>; 2],
    pub(crate) error_output: String,
    library_locations: Vec<crate::LocatedDatum>,
    pub(crate) host_output_bytes: usize,
    pub(crate) host_finished: bool,
    pub(crate) last_expansion_cost: u64,
    pub(crate) cancellation: crate::Cancellation,
    external_cancellation: bool,
    pub(crate) native_libraries: Vec<crate::NativeLibrary>,
    pub(crate) native_functions: Vec<crate::native::Registration>,
    pub(crate) roots: crate::values::Roots,
    pub(crate) files: crate::files::Session,
    pub(crate) current_ports: Vec<Value>,
    pub(crate) standard_ports: Vec<Value>,
    pub(crate) command_line: Vec<String>,
    pub(crate) eof: Value,
    pub(crate) codecs: Vec<Value>,
    pub(crate) native_transcoder: Value,
    pub(crate) realm: compiler::Realm,
    pub(crate) expansion: compiler::Expansion,
    library_sources: Vec<Datum>,
    library_initializers: BTreeMap<usize, Value>,
    library_states: BTreeMap<usize, bool>,
    pub(crate) limits: Limits,
    pub(crate) heap: Heap,
    pub(crate) global: Value,
    standard: Value,
    functions: Vec<Function>,
    frames: Vec<Frame>,
    hosts: Vec<Host>,
    output: String,
    result: Option<Bundle>,
    pending: Option<(Value, Bundle)>,
    exit_status: Option<i32>,
    running: bool,
    cancelled: bool,
    stats: Statistics,
    since_gc: usize,
    gc_objects: usize,
    gc_bytes: usize,
    pub(crate) syntax_temporary: u64,
    dynamic: Vec<Dynamic>,
    dynamic_id: u64,
    pub(crate) record_uids: BTreeMap<String, Value>,
    pub(crate) condition_types: BTreeMap<String, Value>,
    activations: Vec<Activation>,
    activation: u64,
    activation_serial: u64,
    expansion_escape: Option<(Continuation, Bundle, Vec<Dynamic>)>,
}
impl Default for Vm {
    fn default() -> Self {
        Self::new(Limits::default()).expect("default VM limits")
    }
}
impl Vm {
    pub fn captured_output(&self) -> &str {
        &self.output
    }
    pub(crate) fn install_compiler_code(&mut self, functions: &[Function]) -> Result<usize> {
        let old: usize = self.functions.iter().map(|f| f.code.len()).sum();
        let added: usize = functions.iter().map(|f| f.code.len()).sum();
        if old.saturating_add(added) > self.limits.code_instructions {
            return Err(Error::new(
                ErrorKind::Resource,
                "Expansion bytecode limit exceeded",
            ));
        }
        let base = self.functions.len();
        let mut functions = functions.to_vec();
        for function in &mut functions {
            for op in &mut function.code {
                match op {
                    Op::Closure(id)
                    | Op::BindValues { function: id, .. }
                    | Op::InvokeLibrary {
                        function: Some(id), ..
                    } => *id += base,
                    Op::SyntaxPlan(plan) => plan.stamp(base),
                    _ => {}
                }
            }
        }
        self.functions.extend(functions);
        Ok(base)
    }
    pub(crate) fn install_library_initializers(
        &mut self,
        initializers: &BTreeMap<usize, usize>,
        base: usize,
    ) -> Result<()> {
        for (&library, &function) in initializers {
            if self.library_initializers.contains_key(&library) {
                continue;
            }
            let closure = self.heap.alloc(Object::Closure {
                function: base + function,
                env: self.global.clone(),
            })?;
            self.library_initializers.insert(library, closure);
        }
        Ok(())
    }
    fn invoke_library(&mut self, library: usize, function: Option<usize>) -> Result<bool> {
        match self.library_states.get(&library) {
            Some(true) => return Ok(false),
            Some(false) => {
                return Err(Error::new(
                    ErrorKind::Assertion,
                    "Incomplete library initialization",
                ));
            }
            None => {}
        }
        let procedure = match self.library_initializers.get(&library) {
            Some(procedure) => procedure.clone(),
            None => match function {
                Some(function) => self.heap.alloc(Object::Closure {
                    function,
                    env: self.global.clone(),
                })?,
                None => return Ok(false),
            },
        };
        self.library_states.insert(library, false);
        self.frames.push(Frame::LibraryInitialized(library));
        self.pending = Some((procedure, Vec::new()));
        Ok(true)
    }
    pub(crate) fn call_expansion(
        &mut self,
        procedure: Value,
        args: Bundle,
        budget: u64,
    ) -> Result<Bundle> {
        if self.expansion_retired {
            return Err(Error::new(ErrorKind::State, "Expansion VM is closed"));
        }
        self.last_expansion_cost = 0;
        // 每个重入层还包含编译器的 Rust 调用帧；在嵌入式栈耗尽前拒绝递归展开。
        if self.activations.len() >= 4 {
            return Err(Error::new(
                ErrorKind::Resource,
                "Expansion activation depth limit exceeded",
            ));
        }
        let nested = self.running;
        if nested {
            self.activations.push(Activation {
                continuation: Continuation {
                    frames: core::mem::take(&mut self.frames),
                    dynamic: self.dynamic.clone(),
                    activation: self.activation,
                },
                pending: self.pending.take(),
                result: self.result.take(),
                exit_status: self.exit_status,
                statistics: self.stats.clone(),
                cancelled: self.cancelled,
            });
        } else {
            self.output.clear();
            self.error_output.clear();
            self.capture_bytes = [Vec::new(), Vec::new()];
            self.host_finished = false;
            self.frames.clear();
            self.dynamic.clear();
            crate::ports::reset(self)?;
        }
        self.activation_serial = self.activation_serial.checked_add(1).ok_or_else(|| {
            Error::new(
                ErrorKind::Resource,
                "Expansion activation identity exhausted",
            )
        })?;
        self.activation = self.activation_serial;
        self.result = None;
        self.exit_status = None;
        self.pending = Some((procedure, args));
        self.cancelled = false;
        self.stats = Statistics::default();
        self.running = true;
        let previous = self.limits.instructions;
        self.limits.instructions = budget;
        let result = (|| {
            loop {
                if let RunState::Complete(_) = self.run_slice(4096)? {
                    break;
                }
            }
            if self.exit_status.is_some() {
                return Err(Error::new(
                    ErrorKind::Syntax,
                    "Cannot exit while evaluating a transformer",
                ));
            }
            self.result
                .clone()
                .ok_or_else(|| Error::new(ErrorKind::State, "Missing transformer result"))
        })();
        self.limits.instructions = previous;
        self.last_expansion_cost = self.stats.instructions;
        if nested {
            let saved = self.activations.pop().unwrap();
            let inner = self.stats.clone();
            self.frames = saved.continuation.frames;
            self.dynamic = saved.continuation.dynamic;
            self.activation = saved.continuation.activation;
            self.pending = saved.pending;
            self.result = saved.result;
            self.exit_status = saved.exit_status;
            self.cancelled = saved.cancelled;
            self.running = true;
            self.stats = saved.statistics;
            self.stats.instructions = self.stats.instructions.saturating_add(inner.instructions);
            self.stats.max_frames = self.stats.max_frames.max(inner.max_frames);
            self.stats.max_stack = self.stats.max_stack.max(inner.max_stack);
            self.stats.collections += inner.collections;
        } else {
            self.activation = 0;
        }
        result
    }
    pub fn new(limits: Limits) -> Result<Self> {
        crate::native::check_entry()?;
        if limits.gc_interval == 0 || limits.syntax_depth > 512 {
            return Err(Error::new(
                ErrorKind::Range,
                "Invalid GC interval or syntax depth (maximum 512)",
            ));
        }
        let mut heap = Heap::new(limits.heap_objects, limits.heap_bytes);
        let mut bindings = BTreeMap::new();
        for name in primitives::NAMES
            .iter()
            .copied()
            .chain(crate::conditions::names())
            .chain(crate::records::NAMES.iter().copied())
            .chain(crate::bytevectors::NAMES.iter().copied())
            .chain(crate::records::INTERNAL.iter().copied())
            .chain(crate::enumerations::NAMES.iter().copied())
            .chain(crate::enumerations::INTERNAL.iter().copied())
            .chain(crate::integers::NAMES.iter().copied())
            .chain(crate::numeric::NAMES.iter().copied())
            .chain(crate::flonums::NAMES.iter().copied())
            .chain(crate::complex::NAMES.iter().copied())
            .chain(crate::promises::INTERNAL.iter().copied())
            .chain(crate::hashtables::INTERNAL.iter().copied())
            .chain(crate::hashtables::NAMES.iter().copied())
            .chain(crate::unicode::NAMES.iter().copied())
            .chain(crate::evaluation::NAMES.iter().copied())
            .chain(crate::ports::NAMES.iter().copied())
            .chain(crate::ports::INTERNAL.iter().copied())
            .chain(crate::codecs::NAMES.iter().copied())
            .chain(crate::custom_ports::INTERNAL.iter().copied())
            .chain(crate::syntax::NAMES.iter().copied())
            .chain(crate::programs::NAMES.iter().copied())
            .chain(crate::files::NAMES.iter().copied())
            .chain(crate::files::INTERNAL.iter().copied())
        {
            bindings.insert(name.into(), Some(Value::Primitive(name)));
        }
        let global = heap.alloc(Object::Env {
            parent: None,
            bindings,
        })?;
        let mut vm = Self {
            raised_span: None,
            last_span: None,
            diagnostic_frame: None,
            debugger: Debugger::default(),
            interactive: false,
            source: None,
            #[cfg(feature = "std")]
            host_wait: None,
            #[cfg(feature = "std")]
            clock: alloc::sync::Arc::new(crate::pending::SystemClock::default()),
            #[cfg(feature = "std")]
            operation_serial: 0,
            #[cfg(feature = "std")]
            operation_identity: crate::pending::Identity::default(),
            #[cfg(feature = "std")]
            cleanup_failures: Vec::new(),
            host_io: None,
            capture_bytes: [Vec::new(), Vec::new()],
            error_output: String::new(),
            library_locations: Vec::new(),
            host_output_bytes: 0,
            host_finished: false,
            last_expansion_cost: 0,
            cancellation: crate::Cancellation::default(),
            external_cancellation: false,
            native_libraries: Vec::new(),
            native_functions: Vec::new(),
            roots: crate::values::Roots::default(),
            files: crate::files::Session::default(),
            codecs: Vec::new(),
            native_transcoder: Value::Unspecified,
            eof: heap.alloc(Object::Eof)?,
            current_ports: Vec::new(),
            standard_ports: Vec::new(),
            command_line: vec!["embedded.ss".into()],
            realm: compiler::Realm::default(),
            expansion: compiler::Expansion::default(),
            library_sources: Vec::new(),
            library_initializers: BTreeMap::new(),
            library_states: BTreeMap::new(),
            limits,
            heap,
            standard: global.clone(),
            global,
            functions: Vec::new(),
            frames: Vec::new(),
            hosts: Vec::new(),
            output: String::new(),
            result: None,
            pending: None,
            exit_status: None,
            running: false,
            cancelled: false,
            stats: Statistics::default(),
            since_gc: 0,
            gc_objects: 0,
            gc_bytes: 0,
            syntax_temporary: 0,
            dynamic: Vec::new(),
            dynamic_id: 0,
            record_uids: BTreeMap::new(),
            condition_types: BTreeMap::new(),
            activations: Vec::new(),
            expansion_retired: false,
            activation: 0,
            activation_serial: 0,
            expansion_escape: None,
        };
        crate::conditions::initialize(&mut vm)?;
        crate::codecs::initialize(&mut vm)?;
        let old_source = vm.limits.source_bytes;
        let old_instructions = vm.limits.instructions;
        vm.limits.source_bytes = old_source
            .max(crate::stdlib::SOURCE.len())
            .max(crate::stdlib::PORT_READER.len());
        vm.limits.instructions = 100_000_000;
        vm.eval(crate::stdlib::SOURCE)?;
        vm.eval(crate::stdlib::PORT_READER)?;
        vm.eval(crate::stdlib::FILES)?;
        vm.limits.source_bytes = old_source;
        vm.limits.instructions = old_instructions;
        let mut bindings = BTreeMap::new();
        for name in primitives::NAMES
            .iter()
            .copied()
            .chain(crate::conditions::names())
            .chain(crate::records::NAMES.iter().copied())
            .chain(crate::bytevectors::NAMES.iter().copied())
        {
            bindings.insert(name.into(), Some(Value::Primitive(name)));
        }
        for &name in crate::enumerations::NAMES {
            bindings.insert(name.into(), Some(Value::Primitive(name)));
        }
        for &name in crate::integers::NAMES {
            bindings.insert(name.into(), Some(Value::Primitive(name)));
        }
        for &name in crate::numeric::NAMES {
            bindings.insert(name.into(), Some(Value::Primitive(name)));
        }
        for &name in crate::flonums::NAMES {
            bindings.insert(name.into(), Some(Value::Primitive(name)));
        }
        for &name in crate::complex::NAMES {
            bindings.insert(name.into(), Some(Value::Primitive(name)));
        }
        for &name in crate::hashtables::NAMES {
            bindings.insert(name.into(), Some(Value::Primitive(name)));
        }
        for &name in crate::unicode::NAMES {
            bindings.insert(name.into(), Some(Value::Primitive(name)));
        }
        for &name in crate::evaluation::NAMES {
            bindings.insert(name.into(), Some(Value::Primitive(name)));
        }
        for &name in crate::programs::NAMES {
            bindings.insert(name.into(), Some(Value::Primitive(name)));
        }
        for &name in crate::files::NAMES {
            bindings.insert(name.into(), Some(Value::Primitive(name)));
        }
        for &name in crate::ports::NAMES {
            bindings.insert(name.into(), Some(Value::Primitive(name)));
        }
        for &name in crate::codecs::NAMES {
            bindings.insert(name.into(), Some(Value::Primitive(name)));
        }
        for (name, value) in &vm.condition_types {
            bindings.insert(name.clone(), Some(value.clone()));
        }
        for name in crate::stdlib::EXPORTS {
            bindings.insert((*name).into(), Some(vm.lookup(&vm.global, name)?));
        }
        vm.global = vm.heap.alloc(Object::Env {
            parent: None,
            bindings,
        })?;
        vm.result = None;
        vm.output.clear();
        vm.stats = Statistics::default();
        vm.collect();
        Ok(vm)
    }
    pub fn register<F>(&mut self, name: &str, callback: F) -> Result<()>
    where
        F: FnMut(&[Datum]) -> Result<Datum> + Send + 'static,
    {
        if self.running {
            return Err(Error::new(
                ErrorKind::State,
                "Cannot register while running",
            ));
        }
        if read(name, &self.limits)? != vec![Datum::Symbol(name.into())] {
            return Err(Error::new(
                ErrorKind::Reader,
                "Host name must be an identifier",
            ));
        }
        let index = self.hosts.len();
        self.bind(
            &self.global.clone(),
            name.into(),
            Some(Value::Host(index)),
            false,
        )?;
        self.hosts.push(Box::new(callback));
        Ok(())
    }
    pub fn start(&mut self, source: &str) -> Result<()> {
        self.start_named("embedded.ss", source)
    }
    /// 交互会话保留库实例、宏环境与端口；普通文件入口仍使用严格的 R6RS body。
    pub fn enable_interaction(&mut self) -> Result<()> {
        if self.running {
            return Err(Error::new(ErrorKind::State, "VM already running"));
        }
        self.interactive = true;
        Ok(())
    }
    pub fn set_instruction_budget(&mut self, budget: u64) -> Result<()> {
        if !(1..=1_000_000_000).contains(&budget) {
            return Err(Error::new(
                ErrorKind::Range,
                "Budget must be between 1 and 1000000000",
            ));
        }
        if self.running {
            return Err(Error::new(ErrorKind::State, "VM already running"));
        }
        self.limits.instructions = budget;
        Ok(())
    }
    pub fn syntax_bindings(&self) -> Vec<String> {
        self.realm.syntax_bindings()
    }
    pub fn interaction_read_line(&mut self) -> Result<Option<String>> {
        if !self.interactive {
            return Err(Error::new(ErrorKind::State, "Not an interaction"));
        }
        let cancellation = core::mem::take(&mut self.cancellation);
        let cancelled = core::mem::replace(&mut self.cancelled, false);
        let budget = core::mem::replace(&mut self.limits.instructions, u64::MAX);
        let instructions = core::mem::replace(&mut self.stats.instructions, 0);
        let result = crate::ports::interaction_line(self);
        self.stats.instructions = instructions;
        self.limits.instructions = budget;
        self.cancelled = cancelled;
        self.cancellation = cancellation;
        result
    }
    pub fn close_interaction(&mut self) -> Result<()> {
        let termination = if self.running {
            self.cancel();
            match self.run_slice(1) {
                Err(e) if e.kind == ErrorKind::Cancelled && e.suppressed.is_empty() => Ok(()),
                Err(e) => Err(e),
                _ => Err(Error::new(
                    ErrorKind::State,
                    "Cancelled interaction did not terminate",
                )),
            }
        } else {
            Ok(())
        };
        self.files.close();
        self.expansion.close_files();
        termination
    }
    pub fn start_named(&mut self, name: &str, source: &str) -> Result<()> {
        if self.running {
            return Err(Error::new(ErrorKind::State, "VM already running"));
        }
        self.source = Some(crate::SourceText::new(name, source));
        self.last_span = None;
        self.debugger.submitted();
        self.start_inner(source)
            .map_err(|error| self.locate_error(error))
    }
    fn locate_error(&self, error: Error) -> Error {
        if error.span.is_some() {
            return error;
        }
        if self.running {
            return error.with_span(
                self.last_span
                    .clone()
                    .unwrap_or_else(|| self.debug_event().source),
            );
        }
        let Some(source) = &self.source else {
            return error;
        };
        let offset = error.offset.unwrap_or(0);
        error.with_span(source.span(offset, offset))
    }
    fn start_inner(&mut self, source: &str) -> Result<()> {
        crate::native::check_entry()?;
        if self.running {
            return Err(Error::new(ErrorKind::State, "VM already running"));
        }
        #[cfg(feature = "std")]
        {
            self.operation_identity.generation = alloc::sync::Arc::new(());
        }
        if !self.external_cancellation {
            self.cancellation = crate::Cancellation::default();
        }
        self.cancellation.check()?;
        self.output.clear();
        self.error_output.clear();
        self.capture_bytes = [Vec::new(), Vec::new()];
        self.host_output_bytes = 0;
        self.host_finished = false;
        if !self.interactive {
            self.files.close();
        }
        let name = self
            .source
            .as_ref()
            .map(|source| source.identity().name.clone())
            .unwrap_or_else(|| "embedded.ss".into());
        let mut reader = crate::DatumReader::with_cancellation(
            name,
            source,
            self.limits.clone(),
            self.cancellation.clone(),
        )?;
        let locations = reader.read_all()?;
        let forms = locations
            .iter()
            .map(|node| node.value.clone())
            .collect::<Vec<_>>();
        if !self.interactive {
            self.library_initializers.clear();
            self.library_states.clear();
        }
        let mut expansion = core::mem::take(&mut self.expansion);
        expansion.locations = locations;
        expansion
            .locations
            .extend(self.library_locations.iter().cloned());
        expansion.used = 0;
        expansion.filesystem = self.files.filesystem.clone();
        expansion.cancellation = self.cancellation.clone();
        expansion.native_functions = self.native_functions.clone();
        expansion.host_io = self.host_io.clone();
        let program = if self.interactive {
            compiler::compile_interaction(
                &forms,
                &self.limits,
                self.realm.clone(),
                &self.library_sources,
                &self.native_libraries,
                &mut expansion,
            )
        } else {
            compiler::compile_libraries(
                &forms,
                &self.limits,
                &self.library_sources,
                &mut expansion,
                &self.native_libraries,
            )
        };
        let output = core::mem::take(&mut expansion.output);
        let error_output = core::mem::take(&mut expansion.error_output);
        self.expansion = expansion;
        self.output(&output)?;
        self.error_output.push_str(&error_output);
        let program = match program {
            Ok(program) => program,
            Err(error) => {
                if !self.interactive {
                    self.expansion.close_files();
                }
                return Err(error);
            }
        };
        let base = self.retain_program(program)?;
        if !self.interactive || self.current_ports.is_empty() {
            crate::ports::reset(self)?;
        }
        self.frames = vec![Frame::Code {
            function: base,
            ip: 0,
            env: self.global.clone(),
            stack: Vec::new(),
        }];
        self.result = None;
        self.pending = None;
        self.dynamic.clear();
        self.exit_status = None;
        self.cancelled = false;
        self.stats = Statistics::default();
        self.stats.instructions = self.expansion.used;
        self.running = true;
        Ok(())
    }
    /// 指定程序参数。每次 command-line 调用都返回独立、可变的快照。
    pub fn set_command_line(&mut self, arguments: Vec<String>) -> Result<()> {
        if self.running {
            return Err(Error::new(ErrorKind::State, "VM already running"));
        }
        crate::programs::validate(&arguments)?;
        self.command_line = arguments;
        Ok(())
    }
    /// 为无 OS 的设备注入文件系统；None 显式撤销文件能力。
    pub fn set_filesystem(
        &mut self,
        filesystem: Option<alloc::sync::Arc<dyn crate::files::FileSystem>>,
    ) -> Result<()> {
        if self.running {
            return Err(Error::new(ErrorKind::State, "VM already running"));
        }
        self.files.close();
        self.files.filesystem = filesystem;
        Ok(())
    }
    pub(crate) fn retain_program(&mut self, mut program: compiler::Program) -> Result<usize> {
        let old: usize = self.functions.iter().map(|f| f.code.len()).sum();
        if old.saturating_add(program.instructions) > self.limits.code_instructions {
            return Err(Error::new(
                ErrorKind::Resource,
                "Retained bytecode limit exceeded",
            ));
        }
        let base = self.functions.len();
        for f in &mut program.functions {
            for op in &mut f.code {
                match op {
                    Op::Closure(id)
                    | Op::BindValues { function: id, .. }
                    | Op::InvokeLibrary {
                        function: Some(id), ..
                    } => *id += base,
                    Op::SyntaxPlan(plan) => plan.stamp(base),
                    _ => {}
                }
            }
        }
        self.functions.extend(program.functions);
        self.install_library_initializers(&program.initializers, base)?;
        self.realm = program.realm;
        Ok(base)
    }
    /// 注册独立库源码；库依赖仅在程序或 environment 显式导入时初始化。
    pub fn add_library_source(&mut self, source: &str) -> Result<()> {
        self.add_library_source_named("library.ss", source)
    }
    pub fn add_library_source_named(&mut self, name: &str, source: &str) -> Result<()> {
        if self.running {
            return Err(Error::new(
                ErrorKind::State,
                "Cannot register library during execution",
            ));
        }
        let mut reader = crate::DatumReader::new(name, source, self.limits.clone())?;
        let forms = reader.read_all()?;
        self.library_sources
            .extend(forms.iter().map(|node| node.value.clone()));
        self.library_locations.extend(forms);
        Ok(())
    }
    pub fn cancel(&mut self) {
        self.cancelled = true;
        self.cancellation.cancel();
    }
    pub fn is_running(&self) -> bool {
        self.running
    }
    pub fn statistics(&self) -> &Statistics {
        &self.stats
    }
    #[cfg(feature = "std")]
    pub(crate) fn in_expansion(&self) -> bool {
        self.activation != 0
    }
    pub fn set_cancellation(&mut self, token: crate::Cancellation) -> Result<()> {
        if self.running {
            return Err(Error::new(
                ErrorKind::State,
                "Cannot change cancellation while running",
            ));
        }
        self.cancellation = token;
        self.external_cancellation = true;
        Ok(())
    }
    pub(crate) fn start_call(&mut self, procedure: Value, arguments: Bundle) -> Result<()> {
        crate::native::check_entry()?;
        if self.running {
            return Err(Error::new(ErrorKind::State, "VM already running"));
        }
        #[cfg(feature = "std")]
        {
            self.operation_identity.generation = alloc::sync::Arc::new(());
        }
        if arguments.len() > 4096 {
            return Err(Error::new(ErrorKind::Arity, "Too many host arguments"));
        }
        if !self.external_cancellation {
            self.cancellation = crate::Cancellation::default();
        }
        self.cancellation.check()?;
        self.frames.clear();
        self.dynamic.clear();
        self.output.clear();
        self.error_output.clear();
        self.capture_bytes = [Vec::new(), Vec::new()];
        self.host_output_bytes = 0;
        self.host_finished = false;
        self.result = None;
        self.exit_status = None;
        self.cancelled = false;
        self.stats = Statistics::default();
        self.pending = Some((procedure, arguments));
        self.running = true;
        Ok(())
    }
    pub(crate) fn charge(&mut self, work: u64) -> Result<()> {
        self.cancellation.check()?;
        if self.cancelled {
            return Err(Error::new(ErrorKind::Cancelled, "Evaluation cancelled"));
        }
        let total = self
            .stats
            .instructions
            .checked_add(work)
            .filter(|n| *n <= self.limits.instructions)
            .ok_or_else(|| Error::new(ErrorKind::Resource, "Instruction budget exhausted"))?;
        self.stats.instructions = total;
        Ok(())
    }
    pub fn eval(&mut self, source: &str) -> Result<Evaluation> {
        self.eval_named("embedded.ss", source)
    }
    pub fn eval_named(&mut self, name: &str, source: &str) -> Result<Evaluation> {
        self.start_named(name, source)?;
        loop {
            #[cfg(feature = "std")]
            if crate::ThreadInterrupt::current().is_interrupted() {
                self.cancel();
            }
            match self.run_slice(4096)? {
                RunState::Complete(result) => return Ok(result),
                #[cfg(feature = "std")]
                RunState::Waiting { .. } => self.wait_for_host(),
                RunState::Yielded => {}
            }
        }
    }
    pub fn run_slice(&mut self, budget: u64) -> Result<RunState> {
        if budget == 0 {
            return Err(Error::new(ErrorKind::Range, "Slice must be positive"));
        }
        if !self.running {
            return Err(Error::new(ErrorKind::State, "VM is not running"));
        }
        let mut outcome = self.run_inner(budget);
        if outcome.is_err() {
            let error = self.locate_error(outcome.as_ref().unwrap_err().clone());
            self.debugger.failure = Some(Box::new(self.debug_snapshot(Some(&error))));
            self.diagnostic_frame = None;
            outcome = Err(error);
            #[cfg(feature = "std")]
            if let Some(token) = self.host_wait.take() {
                let error = outcome.err().unwrap();
                outcome = Err(self.abandon_operation(token, crate::PendingState::Cancelled, error));
            }
            if self.activation == 0 && !self.interactive {
                self.files.close();
                self.expansion.close_files();
            }
            self.frames.clear();
            self.running = false;
            self.result = None;
            self.pending = None;
            self.dynamic.clear();
            self.collect();
            if let Err(flush) = self.finish_host_io() {
                if let Err(error) = &mut outcome {
                    error.suppressed.push(flush);
                }
            }
        }
        outcome.map_err(|error| self.locate_error(error))
    }
    fn run_inner(&mut self, budget: u64) -> Result<RunState> {
        for _ in 0..budget {
            self.cancellation.check()?;
            if self.cancelled {
                return Err(Error::new(ErrorKind::Cancelled, "Evaluation cancelled"));
            }
            if self.result.is_some() {
                return self.finish();
            }
            if self.interactive && self.debugger.active() {
                let event = self.debug_event();
                let aliases = self.debug_aliases();
                if self.debugger.before(event, &aliases) {
                    return Ok(RunState::Yielded);
                }
            }
            #[cfg(feature = "std")]
            if self.host_wait.is_some() && self.stats.instructions >= self.limits.instructions {
                self.charge(1)?;
            }
            #[cfg(feature = "std")]
            if let Some(token) = &self.host_wait {
                if !token.ready() {
                    return Ok(RunState::Waiting {
                        remaining: token.remaining(),
                    });
                }
            }
            self.charge(1)?;
            if self.since_gc >= self.limits.gc_interval
                || self.heap.live >= self.gc_objects
                || self.heap.bytes >= self.gc_bytes
            {
                self.collect();
            }
            self.since_gc += 1;
            if let Err(error) = self.step() {
                if let Some((target, _, _)) = &self.expansion_escape {
                    if target.activation == self.activation {
                        let (target, values, dynamic) = self.expansion_escape.take().unwrap();
                        self.dynamic = dynamic;
                        self.transfer(target, values)?;
                        continue;
                    }
                    return Err(error);
                }
                if matches!(
                    error.kind,
                    ErrorKind::Resource
                        | ErrorKind::Cancelled
                        | ErrorKind::Uncaught
                        | ErrorKind::State
                        | ErrorKind::Fatal
                ) || !self
                    .dynamic
                    .iter()
                    .any(|c| matches!(c.kind, DynamicKind::Handler(_)))
                {
                    return Err(error);
                }
                let kind = match error.kind {
                    ErrorKind::Unbound => "&undefined",
                    ErrorKind::Reader => "&lexical",
                    ErrorKind::Compile | ErrorKind::Syntax => "&syntax",
                    ErrorKind::Unsupported => "&implementation-restriction",
                    _ => "&assertion",
                };
                let condition = if let Some(condition) = &error.condition {
                    self.roots.get(condition)?
                } else {
                    self.failure_condition(kind, &error.message, None, Vec::new())?
                };
                self.raise(condition, false)?;
                self.diagnostic_frame = None;
            }
            let stack: usize = self
                .frames
                .iter()
                .map(|f| match f {
                    Frame::Code { stack, .. } => stack.iter().map(Vec::len).sum(),
                    _ => 0,
                })
                .sum::<usize>()
                + self
                    .pending
                    .as_ref()
                    .map_or(0, |(_, values)| values.len() + 1);
            self.stats.max_frames = self.stats.max_frames.max(self.frames.len());
            self.stats.max_stack = self.stats.max_stack.max(stack);
            if self.frames.len() > self.limits.frames || stack > self.limits.stack_values {
                return Err(Error::new(
                    ErrorKind::Resource,
                    "Frame or operand stack limit exceeded",
                ));
            }
        }
        if self.result.is_some() {
            self.finish()
        } else {
            #[cfg(feature = "std")]
            if self.host_wait.is_some() && self.stats.instructions >= self.limits.instructions {
                self.charge(1)?;
            }
            #[cfg(feature = "std")]
            if let Some(token) = &self.host_wait {
                return Ok(RunState::Waiting {
                    remaining: token.remaining(),
                });
            }
            Ok(RunState::Yielded)
        }
    }
    fn finish(&mut self) -> Result<RunState> {
        self.finish_host_io()?;
        if self.activation == 0 && !self.interactive {
            self.files.close();
            self.expansion.close_files();
        }
        let mut values = Vec::new();
        for value in self.result.as_ref().unwrap() {
            if *value != Value::Unspecified {
                values.push(self.render(value, false)?);
            }
        }
        self.collect();
        self.stats.collections = self.heap.collections;
        self.stats.heap_objects = self.heap.live;
        self.stats.heap_bytes = self.heap.bytes;
        self.running = false;
        let objects = self
            .result
            .as_ref()
            .unwrap()
            .iter()
            .cloned()
            .map(|value| self.roots.keep(value))
            .collect();
        Ok(RunState::Complete(Evaluation {
            values,
            objects,
            output: self.output.clone(),
            error_output: self.error_output.clone(),
            exit_status: self.exit_status,
            statistics: self.stats.clone(),
        }))
    }
    pub fn collect_garbage(&mut self) {
        self.collect();
    }
    fn collect(&mut self) {
        let mut roots = vec![self.global.clone(), self.standard.clone()];
        self.roots.trace(&mut roots);
        self.files.roots(&mut roots);
        roots.push(self.eof.clone());
        roots.push(self.native_transcoder.clone());
        roots.extend_from_slice(&self.codecs);
        roots.extend_from_slice(&self.current_ports);
        roots.extend_from_slice(&self.standard_ports);
        roots.extend(self.library_initializers.values().cloned());
        for activation in &self.activations {
            activation.continuation.roots(&mut roots);
            if let Some((procedure, args)) = &activation.pending {
                roots.push(procedure.clone());
                roots.extend_from_slice(args);
            }
            if let Some(values) = &activation.result {
                roots.extend_from_slice(values);
            }
        }
        if let Some((target, values, dynamic)) = &self.expansion_escape {
            target.roots(&mut roots);
            roots.extend_from_slice(values);
            for context in dynamic {
                context.roots(&mut roots);
            }
        }
        for function in &self.functions {
            for op in &function.code {
                if let Op::SyntaxPlan(plan) = op {
                    plan.roots(&mut roots);
                }
            }
        }
        for f in &self.frames {
            f.roots(&mut roots);
        }
        for context in &self.dynamic {
            context.roots(&mut roots);
        }
        roots.extend(self.record_uids.values().cloned());
        roots.extend(self.condition_types.values().cloned());
        if let Some(v) = &self.result {
            roots.extend_from_slice(v);
        }
        if let Some((proc, args)) = &self.pending {
            roots.push(proc.clone());
            roots.extend_from_slice(args);
        }
        self.heap.collect(roots);
        self.since_gc = 0;
        // 阈值基于存活量增长，防止常驻对象超过半堆后每条指令都触发 GC。
        self.gc_objects = self
            .heap
            .live
            .saturating_add((self.heap.live / 2).max(64))
            .min(self.limits.heap_objects);
        self.gc_bytes = self
            .heap
            .bytes
            .saturating_add((self.heap.bytes / 2).max(4096))
            .min(self.limits.heap_bytes);
    }
    fn stack(&mut self) -> Result<&mut Vec<Bundle>> {
        match self.frames.last_mut() {
            Some(Frame::Code { stack, .. }) => Ok(stack),
            _ => Err(Error::new(ErrorKind::State, "Missing code frame")),
        }
    }
    fn pop_bundle(&mut self) -> Result<Bundle> {
        self.stack()?
            .pop()
            .ok_or_else(|| Error::new(ErrorKind::State, "Empty operand stack"))
    }
    fn pop(&mut self) -> Result<Value> {
        single(self.pop_bundle()?)
    }
    fn push(&mut self, value: Value) -> Result<()> {
        self.stack()?.push(vec![value]);
        Ok(())
    }
    fn deliver(&mut self, mut values: Bundle) -> Result<()> {
        loop {
            match self.frames.last() {
                Some(Frame::Code { .. }) => self.stack()?.push(values),
                Some(Frame::Receiver(_)) => {
                    let Some(Frame::Receiver(consumer)) = self.frames.pop() else {
                        unreachable!()
                    };
                    self.pending = Some((consumer, values));
                }
                Some(_) => match self.frames.pop().unwrap() {
                    Frame::WindEnter(context, thunk) => {
                        self.dynamic.push(context.clone());
                        self.frames.push(Frame::WindExit(context));
                        self.pending = Some((thunk, Vec::new()));
                    }
                    Frame::WindExit(context) => {
                        self.remove_dynamic(context.id);
                        let DynamicKind::Wind {
                            after, handlers, ..
                        } = context.kind
                        else {
                            unreachable!()
                        };
                        self.set_handlers(handlers);
                        self.frames.push(Frame::Preserve(values));
                        self.pending = Some((after, Vec::new()));
                    }
                    Frame::Preserve(saved) => {
                        values = saved;
                        continue;
                    }
                    Frame::LibraryInitialized(library) => {
                        if self.library_states.get(&library) == Some(&true) {
                            return Err(Error::new(
                                ErrorKind::Assertion,
                                "Library initialization continuation reentered",
                            ));
                        }
                        self.library_states.insert(library, true);
                        return Ok(());
                    }
                    Frame::HandlerExit(id) => {
                        self.remove_dynamic(id);
                        continue;
                    }
                    Frame::Raised {
                        dynamic,
                        continuable,
                    } => {
                        if continuable {
                            self.dynamic = dynamic;
                            continue;
                        }
                        let condition = self.condition("&non-continuable", Vec::new())?;
                        return self.raise(condition, false);
                    }
                    Frame::Transfer {
                        target,
                        values,
                        entering,
                    } => {
                        if let Some(context) = entering {
                            self.dynamic.push(context);
                        }
                        return self.transfer(*target, values);
                    }
                    _ => unreachable!(),
                },
                None => self.result = Some(values),
            }
            return Ok(());
        }
    }
    fn remove_dynamic(&mut self, id: u64) {
        if let Some(index) = self.dynamic.iter().rposition(|context| context.id == id) {
            self.dynamic.remove(index);
        }
    }
    fn handlers(&self) -> Vec<Dynamic> {
        self.dynamic
            .iter()
            .filter(|c| matches!(c.kind, DynamicKind::Handler(_)))
            .cloned()
            .collect()
    }
    fn set_handlers(&mut self, handlers: Vec<Dynamic>) {
        self.dynamic
            .retain(|c| matches!(c.kind, DynamicKind::Wind { .. }));
        self.dynamic.extend(handlers);
    }
    fn context(&mut self, kind: DynamicKind) -> Result<Dynamic> {
        self.dynamic_id = self
            .dynamic_id
            .checked_add(1)
            .ok_or_else(|| Error::new(ErrorKind::Resource, "Dynamic extent identity exhausted"))?;
        Ok(Dynamic {
            id: self.dynamic_id,
            kind,
        })
    }
    // 钩子也由派发循环调用；钩子中的续延跳转可以直接替换整个传递过程。
    fn transfer(&mut self, target: Continuation, values: Bundle) -> Result<()> {
        let winds = self
            .dynamic
            .iter()
            .filter(|c| matches!(c.kind, DynamicKind::Wind { .. }))
            .cloned()
            .collect::<Vec<_>>();
        let destination = target
            .dynamic
            .iter()
            .filter(|c| matches!(c.kind, DynamicKind::Wind { .. }))
            .cloned()
            .collect::<Vec<_>>();
        let common = winds
            .iter()
            .zip(&destination)
            .take_while(|(a, b)| a.id == b.id)
            .count();
        self.frames.clear();
        if winds.len() > common {
            let context = winds.last().unwrap().clone();
            self.remove_dynamic(context.id);
            if let DynamicKind::Wind {
                after, handlers, ..
            } = context.kind
            {
                self.set_handlers(handlers);
                self.frames.push(Frame::Transfer {
                    target: Box::new(target),
                    values,
                    entering: None,
                });
                self.pending = Some((after, Vec::new()));
                return Ok(());
            }
        }
        if winds.len() < destination.len() {
            let context = destination[winds.len()].clone();
            if let DynamicKind::Wind {
                before, handlers, ..
            } = &context.kind
            {
                self.set_handlers(handlers.clone());
                let before = before.clone();
                self.frames.push(Frame::Transfer {
                    target: Box::new(target),
                    values,
                    entering: Some(context),
                });
                self.pending = Some((before, Vec::new()));
                return Ok(());
            }
        }
        self.dynamic = target.dynamic;
        self.frames = target.frames;
        self.deliver(values)
    }
    fn raise(&mut self, condition: Value, continuable: bool) -> Result<()> {
        let Some(index) = self
            .dynamic
            .iter()
            .rposition(|context| matches!(context.kind, DynamicKind::Handler(_)))
        else {
            let mut error = Error::new(ErrorKind::Uncaught, self.render(&condition, false)?);
            error.raised = self
                .export(&condition, 0, &mut BTreeSet::new())
                .ok()
                .map(Box::new);
            return Err(error);
        };
        let DynamicKind::Handler(handler) = self.dynamic[index].kind.clone() else {
            unreachable!()
        };
        let saved = self.dynamic.clone();
        self.dynamic.remove(index);
        self.frames.push(Frame::Raised {
            dynamic: saved,
            continuable,
        });
        self.pending = Some((handler, vec![condition]));
        Ok(())
    }
    fn step(&mut self) -> Result<()> {
        #[cfg(feature = "std")]
        if self.host_wait.is_some() {
            let values = self.resume_host()?;
            return self.deliver(values);
        }
        // 多值接收器也经指令循环派发，避免返回链递归耗尽 Rust 栈。
        if let Some((proc, args)) = self.pending.take() {
            return self.invoke(proc, args);
        }
        let (op, env) = match self.frames.last_mut() {
            Some(Frame::Code {
                function, ip, env, ..
            }) => {
                let op = self.functions[*function]
                    .code
                    .get(*ip)
                    .cloned()
                    .ok_or_else(|| Error::new(ErrorKind::State, "Invalid instruction pointer"))?;
                if let Some(span) = self.functions[*function]
                    .locations
                    .get(*ip)
                    .cloned()
                    .flatten()
                {
                    self.last_span = Some(span);
                }
                *ip += 1;
                (op, env.clone())
            }
            _ => return Err(Error::new(ErrorKind::State, "Missing frame")),
        };
        match op {
            Op::InvokeLibrary { library, function } => {
                self.invoke_library(library, function)?;
            }
            Op::Builtin(name) => self.push(Value::Primitive(name))?,
            Op::NativeHost(index) => self.push(Value::NativeHost(index))?,
            Op::SyntaxPlan(plan) => {
                let value = self.heap.alloc(Object::SyntaxPlan(plan))?;
                self.push(value)?;
            }
            Op::Constant(d) => {
                let v = self.import(&d, false, 0)?;
                self.push(v)?;
            }
            Op::Load(name) => {
                if let Some(library) = crate::libraries::library_slot(&name) {
                    if !self.library_states.contains_key(&library)
                        && self.invoke_library(library, None)?
                    {
                        if let Some(Frame::Code { ip, .. }) = self
                            .frames
                            .iter_mut()
                            .rev()
                            .find(|frame| matches!(frame, Frame::Code { .. }))
                        {
                            *ip -= 1;
                        }
                        return Ok(());
                    }
                }
                let value = self.lookup(
                    if name.starts_with("\0library:") {
                        &self.global
                    } else {
                        &env
                    },
                    &name,
                )?;
                self.push(value)?;
            }
            Op::Standard(name) => {
                let value = self.standard_procedure(&name)?;
                self.push(value)?;
            }
            Op::Declare(name) => {
                self.bind(&env, name, None, false)?;
            }
            Op::Define(name) => {
                let value = self.pop()?;
                if let Ok(Object::Closure { function, .. }) = self.heap.get(&value) {
                    if self.functions[*function].name.is_empty() {
                        self.functions[*function].name = name.clone();
                    }
                }
                let target = if name.starts_with("\0library:") {
                    self.global.clone()
                } else {
                    env.clone()
                };
                self.bind(&target, name, Some(value), false)?;
                self.push(Value::Unspecified)?;
            }
            Op::Initialize(name) => {
                let value = self.pop()?;
                let Object::Env { bindings, .. } = self.heap.get(&env)? else {
                    unreachable!()
                };
                if bindings.get(&name) != Some(&None) {
                    return Err(Error::new(
                        ErrorKind::Assertion,
                        "Initializer continuation invoked more than once",
                    ));
                }
                self.bind(&env, name, Some(value), false)?;
                self.push(Value::Unspecified)?;
            }
            Op::Set(name) => {
                let value = self.pop()?;
                let target = if name.starts_with("\0library:") {
                    self.global.clone()
                } else {
                    env.clone()
                };
                self.bind(&target, name, Some(value), true)?;
                self.push(Value::Unspecified)?;
            }
            Op::Pop => {
                self.pop_bundle()?;
            }
            Op::Dup => {
                let v = self.pop()?;
                self.push(v.clone())?;
                self.push(v)?;
            }
            Op::Swap => {
                let b = self.pop_bundle()?;
                let a = self.pop_bundle()?;
                self.stack()?.push(b);
                self.stack()?.push(a);
            }
            Op::CaseLambda(n) => {
                let mut closures = Vec::new();
                for _ in 0..n {
                    closures.push(self.pop()?);
                }
                closures.reverse();
                let value = self.heap.alloc(Object::CaseClosure(closures))?;
                self.push(value)?;
            }
            Op::CaseMatch(datums) => {
                let key = self.pop()?;
                let mut found = false;
                for d in datums {
                    let value = self.import(&d, false, 0)?;
                    if primitives::eqv(self, &key, &value) {
                        found = true;
                        break;
                    }
                }
                self.push(Value::Boolean(found))?;
            }
            Op::BindValues {
                function,
                groups,
                tail,
            } => {
                let mut bundles = Vec::new();
                for _ in &groups {
                    bundles.push(self.pop_bundle()?);
                }
                bundles.reverse();
                let mut bindings = BTreeMap::new();
                for ((names, rest), values) in groups.into_iter().zip(bundles) {
                    if values.len() < names.len() || (rest.is_none() && values.len() != names.len())
                    {
                        return Err(Error::new(
                            ErrorKind::Arity,
                            "Values binding count mismatch",
                        ));
                    }
                    for (name, value) in names.iter().zip(&values) {
                        bindings.insert(name.clone(), Some(value.clone()));
                    }
                    if let Some(name) = rest {
                        let value = self.list(&values[names.len()..], Value::Nil, true)?;
                        bindings.insert(name, Some(value));
                    }
                }
                let env = self.heap.alloc(Object::Env {
                    parent: Some(env),
                    bindings,
                })?;
                if tail {
                    self.frames.pop();
                }
                self.frames.push(Frame::Code {
                    function,
                    ip: 0,
                    env,
                    stack: Vec::new(),
                });
            }
            Op::Jump(to) => self.jump(to)?,
            Op::JumpFalse(to) => {
                if !self.pop()?.truth() {
                    self.jump(to)?;
                }
            }
            Op::Closure(function) => {
                let v = self.heap.alloc(Object::Closure { function, env })?;
                self.push(v)?;
            }
            Op::Call(n, tail) => {
                let mut args = Vec::with_capacity(n);
                for _ in 0..n {
                    args.push(self.pop()?);
                }
                args.reverse();
                let proc = self.pop()?;
                let retired = if tail { self.frames.pop() } else { None };
                if let Err(error) = self.invoke(proc, args) {
                    self.diagnostic_frame = retired;
                    return Err(error);
                }
            }
            Op::Return => {
                let values = self.pop_bundle()?;
                self.frames.pop();
                self.deliver(values)?;
            }
        }
        Ok(())
    }
    fn jump(&mut self, to: usize) -> Result<()> {
        if let Some(Frame::Code { ip, .. }) = self.frames.last_mut() {
            *ip = to;
            Ok(())
        } else {
            Err(Error::new(ErrorKind::State, "Missing jump frame"))
        }
    }
    fn invoke(&mut self, mut proc: Value, mut args: Bundle) -> Result<()> {
        loop {
            match proc {
                Value::Primitive(name) => match primitives::call(self, name, args)? {
                    primitives::Action::Return(values) => return self.deliver(values),
                    primitives::Action::Apply(p, a) => {
                        proc = p;
                        args = a;
                    }
                    primitives::Action::Initialize(producer, result) => {
                        self.frames.push(Frame::Preserve(vec![result]));
                        proc = producer;
                        args = Vec::new();
                    }
                    primitives::Action::Values(producer, consumer) => {
                        self.frames.push(Frame::Receiver(consumer));
                        proc = producer;
                        args = Vec::new();
                    }
                    primitives::Action::Capture(p) => {
                        let k = self.heap.alloc(Object::Continuation(Continuation {
                            frames: self.frames.clone(),
                            dynamic: self.dynamic.clone(),
                            activation: self.activation,
                        }))?;
                        proc = p;
                        args = vec![k];
                    }
                    primitives::Action::Wind(before, thunk, after) => {
                        let handlers = self.handlers();
                        let context = self.context(DynamicKind::Wind {
                            before: before.clone(),
                            after,
                            handlers,
                        })?;
                        self.frames.push(Frame::WindEnter(context, thunk));
                        proc = before;
                        args = Vec::new();
                    }
                    primitives::Action::WithHandler(handler, thunk) => {
                        let context = self.context(DynamicKind::Handler(handler))?;
                        self.frames.push(Frame::HandlerExit(context.id));
                        self.dynamic.push(context);
                        proc = thunk;
                        args = Vec::new();
                    }
                    primitives::Action::Raise(condition, continuable) => {
                        return self.raise(condition, continuable);
                    }
                    primitives::Action::RaiseCoded(condition, kind) => {
                        let span = self.raised_span.take();
                        return self.raise(condition, false).map_err(|mut error| {
                            if error.kind == ErrorKind::Uncaught {
                                error.kind = kind;
                            }
                            if let Some(span) = span {
                                error = error.with_span(span);
                            }
                            error
                        });
                    }
                    primitives::Action::Exit(code) => {
                        self.frames.clear();
                        self.exit_status = Some(code);
                        self.result = Some(vec![Value::Unspecified]);
                        return Ok(());
                    }
                },
                Value::NativeHost(index) => {
                    return match crate::native::invoke(self, index, args)? {
                        Some(values) => self.deliver(values),
                        None => Ok(()),
                    };
                }
                Value::Host(index) => {
                    let input = args
                        .iter()
                        .map(|v| self.export(v, 0, &mut BTreeSet::new()))
                        .collect::<Result<Vec<_>>>()?;
                    let output = (self.hosts[index])(&input)?;
                    let value = self.import(&output, true, 0)?;
                    return self.deliver(vec![value]);
                }
                _ => match self.heap.get(&proc)?.clone() {
                    Object::Native(native) => match native.call(self, args)? {
                        primitives::Action::Return(values) => return self.deliver(values),
                        primitives::Action::Apply(p, a) => {
                            proc = p;
                            args = a;
                        }
                        _ => {
                            return Err(Error::new(
                                ErrorKind::State,
                                "Invalid record native action",
                            ));
                        }
                    },
                    Object::CaseClosure(clauses) => {
                        let mut selected = None;
                        for closure in clauses {
                            let Object::Closure { function, .. } = self.heap.get(&closure)? else {
                                return Err(Error::new(
                                    ErrorKind::State,
                                    "Invalid case-lambda clause",
                                ));
                            };
                            let f = &self.functions[*function];
                            if args.len() >= f.params.len()
                                && (f.rest.is_some() || args.len() == f.params.len())
                            {
                                selected = Some(closure);
                                break;
                            }
                        }
                        proc = selected.ok_or_else(|| {
                            Error::new(ErrorKind::Arity, "No matching case-lambda clause")
                        })?;
                    }
                    Object::Closure { function, env } => {
                        let f = &self.functions[function];
                        if args.len() < f.params.len()
                            || (f.rest.is_none() && args.len() != f.params.len())
                        {
                            return Err(Error::new(
                                ErrorKind::Arity,
                                "Closure argument count mismatch",
                            ));
                        }
                        let mut bindings = BTreeMap::new();
                        for (name, value) in f.params.iter().zip(&args) {
                            bindings.insert(name.clone(), Some(value.clone()));
                        }
                        let rest = f.rest.clone();
                        let required = f.params.len();
                        if let Some(name) = rest {
                            let value = self.list(&args[required..], Value::Nil, true)?;
                            bindings.insert(name, Some(value));
                        }
                        let env = self.heap.alloc(Object::Env {
                            parent: Some(env),
                            bindings,
                        })?;
                        self.frames.push(Frame::Code {
                            function,
                            ip: 0,
                            env,
                            stack: Vec::new(),
                        });
                        return Ok(());
                    }
                    Object::Continuation(target) => {
                        if target.activation != self.activation
                            && self
                                .activations
                                .iter()
                                .any(|saved| saved.continuation.activation == target.activation)
                        {
                            self.expansion_escape = Some((target, args, self.dynamic.clone()));
                            return Err(Error::new(
                                ErrorKind::State,
                                "Expansion continuation transfer",
                            ));
                        }
                        return self.transfer(target, args);
                    }
                    _ => return Err(Error::new(ErrorKind::Type, "Expected procedure")),
                },
            }
        }
    }
    pub(crate) fn lookup(&self, env: &Value, name: &str) -> Result<Value> {
        let mut env = env.clone();
        loop {
            let Object::Env { parent, bindings } = self.heap.get(&env)? else {
                return Err(Error::new(ErrorKind::State, "Expected environment"));
            };
            if let Some(value) = bindings.get(name) {
                return value.clone().ok_or_else(|| {
                    Error::new(
                        ErrorKind::Uninitialized,
                        format!("Uninitialized binding: {name}"),
                    )
                });
            }
            if let Some(p) = parent {
                env = p.clone();
            } else {
                return Err(Error::new(
                    ErrorKind::Unbound,
                    format!("Unbound identifier: {name}"),
                ));
            }
        }
    }
    pub(crate) fn bind(
        &mut self,
        env: &Value,
        name: String,
        value: Option<Value>,
        assign: bool,
    ) -> Result<()> {
        let mut env = env.clone();
        loop {
            let Object::Env {
                parent,
                mut bindings,
            } = self.heap.get(&env)?.clone()
            else {
                return Err(Error::new(ErrorKind::State, "Expected environment"));
            };
            if !assign || bindings.contains_key(&name) {
                if assign && bindings.get(&name) == Some(&None) {
                    return Err(Error::new(
                        ErrorKind::Uninitialized,
                        "Assignment before initialization",
                    ));
                }
                bindings.insert(name, value);
                return self.heap.replace(&env, Object::Env { parent, bindings });
            }
            if let Some(p) = parent {
                env = p;
            } else {
                return Err(Error::new(
                    ErrorKind::Unbound,
                    format!("Unbound assignment: {name}"),
                ));
            }
        }
    }
    pub(crate) fn number(&self, value: &Value) -> Result<Number> {
        match self.heap.get(value)? {
            Object::Number(n) => Ok(n.clone()),
            _ => Err(Error::new(ErrorKind::Type, "Expected number")),
        }
    }
    pub(crate) fn standard_procedure(&self, name: &str) -> Result<Value> {
        self.lookup(&self.standard, name)
    }
    pub(crate) fn num(&mut self, number: Number) -> Result<Value> {
        let n = number.bounded(self.limits.number_bits)?;
        self.heap.alloc(Object::Number(n))
    }
    pub(crate) fn list(
        &mut self,
        values: &[Value],
        mut tail: Value,
        mutable: bool,
    ) -> Result<Value> {
        for value in values.iter().rev() {
            tail = self
                .heap
                .alloc(Object::Pair(value.clone(), tail, mutable))?;
        }
        Ok(tail)
    }
    pub(crate) fn elements(&self, value: &Value) -> Result<Bundle> {
        let mut result = Vec::new();
        let mut seen = BTreeSet::new();
        let mut tail = value.clone();
        while tail != Value::Nil {
            if !seen.insert(object_id(&tail)?) {
                return Err(Error::new(ErrorKind::Type, "Cyclic list"));
            }
            let Object::Pair(a, b, _) = self.heap.get(&tail)? else {
                return Err(Error::new(ErrorKind::Type, "Expected proper list"));
            };
            result.push(a.clone());
            tail = b.clone();
        }
        Ok(result)
    }
    pub(crate) fn output(&mut self, text: &str) -> Result<()> {
        if text.len() > self.limits.output_bytes.saturating_sub(self.output.len()) {
            return Err(Error::new(ErrorKind::Resource, "Output limit exceeded"));
        }
        self.output.push_str(text);
        Ok(())
    }
    pub(crate) fn import(&mut self, d: &Datum, mutable: bool, depth: usize) -> Result<Value> {
        if self.running {
            self.cancellation.check()?;
        }
        if depth > self.limits.syntax_depth {
            return Err(Error::new(ErrorKind::Resource, "Host datum depth exceeded"));
        }
        Ok(match d {
            Datum::Unspecified => Value::Unspecified,
            Datum::Boolean(b) => Value::Boolean(*b),
            Datum::Character(c) => Value::Character(*c),
            Datum::Symbol(n) => Value::Symbol(n.clone()),
            Datum::Number(n) => return self.num(n.clone()),
            Datum::String(s) => self
                .heap
                .alloc(Object::String(s.chars().collect(), mutable))?,
            Datum::Bytevector(v) => self.heap.alloc(Object::Bytevector(v.clone(), mutable))?,
            Datum::Vector(v) => {
                let xs = v
                    .iter()
                    .map(|d| self.import(d, mutable, depth + 1))
                    .collect::<Result<Vec<_>>>()?;
                self.heap.alloc(Object::Vector(xs, mutable))?
            }
            Datum::List(xs, tail) => {
                let values = xs
                    .iter()
                    .map(|d| self.import(d, mutable, depth + 1))
                    .collect::<Result<Vec<_>>>()?;
                let tail = tail
                    .as_deref()
                    .map(|d| self.import(d, mutable, depth + 1))
                    .transpose()?
                    .unwrap_or(Value::Nil);
                self.list(&values, tail, mutable)?
            }
        })
    }
    pub(crate) fn export(
        &self,
        value: &Value,
        depth: usize,
        path: &mut BTreeSet<usize>,
    ) -> Result<Datum> {
        if self.running {
            self.cancellation.check()?;
        }
        if depth > self.limits.syntax_depth {
            return Err(Error::new(
                ErrorKind::Resource,
                "Value traversal depth exceeded",
            ));
        }
        Ok(match value {
            Value::Unspecified => Datum::Unspecified,
            Value::Nil => Datum::list(Vec::new()),
            Value::Boolean(b) => Datum::Boolean(*b),
            Value::Character(c) => Datum::Character(*c),
            Value::Symbol(s) => Datum::Symbol(s.clone()),
            Value::Object(id) => {
                if !path.insert(*id) {
                    return Err(Error::new(
                        ErrorKind::Assertion,
                        "Cyclic value cannot cross datum boundary",
                    ));
                }
                let result = match self.heap.get(value)? {
                    Object::Number(n) => Datum::Number(n.clone()),
                    Object::String(s, _) => Datum::String(s.iter().collect()),
                    Object::Bytevector(v, _) => Datum::Bytevector(v.clone()),
                    Object::Pair(a, b, _) => {
                        let mut elements = vec![self.export(a, depth + 1, path)?];
                        let mut tail = b.clone();
                        let mut chain = Vec::new();
                        while let Ok(Object::Pair(a, b, _)) = self.heap.get(&tail) {
                            let id = object_id(&tail)?;
                            if !path.insert(id) {
                                return Err(Error::new(
                                    ErrorKind::Assertion,
                                    "Cyclic value cannot cross datum boundary",
                                ));
                            }
                            chain.push(id);
                            elements.push(self.export(a, depth + 1, path)?);
                            tail = b.clone();
                        }
                        let rest = if tail == Value::Nil {
                            None
                        } else {
                            Some(Box::new(self.export(&tail, depth + 1, path)?))
                        };
                        for id in chain {
                            path.remove(&id);
                        }
                        Datum::List(elements, rest)
                    }
                    Object::Vector(xs, _) => Datum::Vector(
                        xs.iter()
                            .map(|x| self.export(x, depth + 1, path))
                            .collect::<Result<Vec<_>>>()?,
                    ),
                    _ => {
                        return Err(Error::new(
                            ErrorKind::Type,
                            "Procedure/environment cannot cross datum boundary",
                        ));
                    }
                };
                path.remove(id);
                result
            }
            _ => {
                return Err(Error::new(
                    ErrorKind::Type,
                    "Procedure cannot cross datum boundary",
                ));
            }
        })
    }
    pub(crate) fn render(&self, value: &Value, display: bool) -> Result<String> {
        fn go(
            vm: &Vm,
            v: &Value,
            display: bool,
            path: &mut BTreeSet<usize>,
            depth: usize,
        ) -> Result<String> {
            if depth > vm.limits.syntax_depth {
                return Err(Error::new(
                    ErrorKind::Resource,
                    "Print nesting limit exceeded",
                ));
            }
            match v {
                Value::Primitive(_) | Value::Host(_) | Value::NativeHost(_) => {
                    Ok("#<procedure>".into())
                }
                Value::Object(id) => {
                    if path.contains(id) {
                        return Ok("#<cycle>".into());
                    }
                    path.insert(*id);
                    let text = match vm.heap.get(v)? {
                        Object::HostReference(reference) => crate::references::marker(reference),
                        Object::Hashtable(_) => "#<hashtable>".into(),
                        Object::EvaluationEnvironment(_) => "#<environment>".into(),
                        Object::Port(_) => "#<port>".into(),
                        Object::Eof => "#<eof>".into(),
                        Object::Codec(_) => "#<codec>".into(),
                        Object::Transcoder(_) => "#<transcoder>".into(),
                        Object::Syntax(_) => "#<syntax>".into(),
                        Object::SyntaxPlan(_) => "#<syntax-plan>".into(),
                        Object::VariableTransformer(_) => "#<variable-transformer>".into(),
                        Object::PortPosition { .. } => "#<custom-port-position>".into(),
                        Object::Number(n) => n.write(),
                        Object::String(s, _) => Datum::String(s.iter().collect()).render(display),
                        Object::Bytevector(b, _) => Datum::Bytevector(b.clone()).write(),
                        Object::Closure { .. }
                        | Object::CaseClosure(_)
                        | Object::Continuation(_) => "#<procedure>".into(),
                        Object::Env { .. } => "#<environment>".into(),
                        Object::Condition(_) => "#<condition>".into(),
                        Object::Promise { .. } => "#<promise>".into(),
                        Object::Enumeration { .. } => "#<enum-set>".into(),
                        Object::RecordType(_) => "#<record-type>".into(),
                        Object::Record(..) => "#<record>".into(),
                        Object::ConstructorDescriptor { .. } => {
                            "#<record-constructor-descriptor>".into()
                        }
                        Object::Native(_) => "#<procedure>".into(),
                        Object::Vector(xs, _) => {
                            let mut text = String::from("#(");
                            for (i, x) in xs.iter().enumerate() {
                                if i > 0 {
                                    text.push(' ');
                                }
                                text.push_str(&go(vm, x, display, path, depth + 1)?);
                            }
                            text.push(')');
                            text
                        }
                        Object::Pair(a, b, _) => {
                            let mut text = String::from("(");
                            text.push_str(&go(vm, a, display, path, depth + 1)?);
                            let mut tail = b.clone();
                            let mut chain = Vec::new();
                            while tail != Value::Nil {
                                let Value::Object(tid) = &tail else {
                                    text.push_str(" . ");
                                    text.push_str(&go(vm, &tail, display, path, depth + 1)?);
                                    break;
                                };
                                if path.contains(tid) {
                                    text.push_str(" . #<cycle>");
                                    break;
                                }
                                if let Object::Pair(a, b, _) = vm.heap.get(&tail)? {
                                    path.insert(*tid);
                                    chain.push(*tid);
                                    text.push(' ');
                                    text.push_str(&go(vm, a, display, path, depth + 1)?);
                                    tail = b.clone();
                                } else {
                                    text.push_str(" . ");
                                    text.push_str(&go(vm, &tail, display, path, depth + 1)?);
                                    break;
                                }
                            }
                            for id in chain {
                                path.remove(&id);
                            }
                            text.push(')');
                            text
                        }
                    };
                    path.remove(id);
                    if text.len() > vm.limits.output_bytes {
                        return Err(Error::new(
                            ErrorKind::Resource,
                            "Printed value limit exceeded",
                        ));
                    }
                    Ok(text)
                }
                _ => Ok(vm.export(v, 0, &mut BTreeSet::new())?.render(display)),
            }
        }
        go(self, value, display, &mut BTreeSet::new(), 0)
    }
}
fn object_id(v: &Value) -> Result<usize> {
    if let Value::Object(id) = v {
        Ok(*id)
    } else {
        Err(Error::new(ErrorKind::Type, "Expected pair"))
    }
}
fn single(mut values: Bundle) -> Result<Value> {
    if values.len() != 1 {
        return Err(Error::new(
            ErrorKind::Values,
            "Single-value context requires one value",
        ));
    }
    Ok(values.pop().unwrap())
}
