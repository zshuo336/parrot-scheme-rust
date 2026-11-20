use super::*;
use alloc::{collections::VecDeque, string::ToString};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DebugMode {
    #[default]
    Continue,
    Instruction,
    Step,
    Next,
    Finish,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DebugTrace {
    #[default]
    Off,
    Calls,
    Instructions,
}
#[derive(Clone, Debug)]
pub struct DebugEvent {
    pub instructions: u64,
    pub source: crate::SourceSpan,
    pub depth: usize,
    pub pc: usize,
    pub operation: String,
    pub procedure: String,
    pub tail_call: bool,
}
impl core::fmt::Display for DebugEvent {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "{} depth={} {} pc={} {}",
            self.instructions, self.depth, self.source, self.pc, self.operation
        )
    }
}
#[derive(Clone, Debug)]
pub struct DebugFrame {
    pub index: usize,
    pub pc: usize,
    pub procedure: String,
    pub source: crate::SourceSpan,
    pub environments: Vec<BTreeMap<String, String>>,
    pub operands: Vec<String>,
}
#[derive(Clone, Debug)]
pub struct DebugSnapshot {
    pub event: DebugEvent,
    pub frames: Vec<DebugFrame>,
    pub globals: BTreeMap<String, String>,
    pub scheduled_procedure: String,
    pub arguments: Vec<String>,
    pub failure: String,
    pub pending: String,
    pub instructions: u64,
    pub budget_remaining: u64,
    pub max_frames: usize,
    pub handlers: usize,
    pub winds: usize,
    pub truncated: bool,
}
#[derive(Clone, Debug)]
pub struct Breakpoint {
    pub id: u64,
    pub source: Option<String>,
    pub line: usize,
    pub procedure: Option<String>,
}
#[derive(Clone, Debug, Default)]
pub struct Debugger {
    breakpoints: Vec<Breakpoint>,
    history: VecDeque<DebugEvent>,
    mode: DebugMode,
    trace: DebugTrace,
    origin: Option<DebugEvent>,
    sequence: u64,
    paused: bool,
    reason: String,
    last_stop: Option<u64>,
    last_trace: Option<u64>,
    breakpoint_location: Option<(String, usize, usize)>,
    pub(crate) failure: Option<Box<DebugSnapshot>>,
}
impl Debugger {
    pub fn break_at(&mut self, source: &str, line: usize) -> Result<u64> {
        if line == 0 {
            return Err(Error::new(ErrorKind::Range, "Line must be positive"));
        }
        self.sequence = self
            .sequence
            .checked_add(1)
            .ok_or_else(|| Error::new(ErrorKind::Resource, "Breakpoint identity exhausted"))?;
        self.breakpoints.push(Breakpoint {
            id: self.sequence,
            source: Some(source.into()),
            line,
            procedure: None,
        });
        Ok(self.sequence)
    }
    pub fn break_procedure(&mut self, name: &str) -> Result<u64> {
        if name.is_empty() {
            return Err(Error::new(ErrorKind::Range, "Procedure name is empty"));
        }
        self.sequence = self
            .sequence
            .checked_add(1)
            .ok_or_else(|| Error::new(ErrorKind::Resource, "Breakpoint identity exhausted"))?;
        self.breakpoints.push(Breakpoint {
            id: self.sequence,
            source: None,
            line: 0,
            procedure: Some(name.into()),
        });
        Ok(self.sequence)
    }
    pub fn breakpoints(&self) -> &[Breakpoint] {
        &self.breakpoints
    }
    pub fn delete(&mut self, id: u64) -> bool {
        let old = self.breakpoints.len();
        self.breakpoints.retain(|b| b.id != id);
        old != self.breakpoints.len()
    }
    pub fn clear_breakpoints(&mut self) {
        self.breakpoints.clear();
        self.breakpoint_location = None;
    }
    pub fn trace(&mut self, trace: DebugTrace) {
        self.trace = trace;
    }
    pub fn history(&self) -> &VecDeque<DebugEvent> {
        &self.history
    }
    pub fn clear_history(&mut self) {
        self.history.clear();
        self.last_trace = None;
    }
    pub fn paused(&self) -> bool {
        self.paused
    }
    pub fn reason(&self) -> &str {
        &self.reason
    }
    pub fn failure_snapshot(&self) -> Option<&DebugSnapshot> {
        self.failure.as_deref()
    }
    pub fn pause(&mut self) {
        self.paused = true;
        self.reason = "entry".into();
    }
    pub fn resume(&mut self, mode: DebugMode, event: DebugEvent) {
        self.mode = mode;
        self.origin = Some(event);
        self.paused = false;
        self.reason.clear();
    }
    pub(super) fn active(&self) -> bool {
        self.paused
            || self.mode != DebugMode::Continue
            || self.trace != DebugTrace::Off
            || !self.breakpoints.is_empty()
    }
    pub(super) fn submitted(&mut self) {
        self.failure = None;
        self.origin = None;
        self.last_stop = None;
        self.last_trace = None;
        self.breakpoint_location = None;
        self.paused = false;
        self.mode = DebugMode::Continue;
    }
    pub(super) fn before(&mut self, event: DebugEvent, aliases: &[String]) -> bool {
        if self.paused {
            return true;
        }
        if self.trace != DebugTrace::Off
            && self.last_trace != Some(event.instructions)
            && (self.trace == DebugTrace::Instructions || event.operation.starts_with("CALL "))
        {
            if self.history.len() == 1024 {
                self.history.pop_front();
            }
            self.last_trace = Some(event.instructions);
            self.history.push_back(event.clone());
        }
        let location = (event.source.name.clone(), event.source.line, event.depth);
        if self.breakpoint_location.as_ref() != Some(&location) {
            self.breakpoint_location = None;
        }
        if self.last_stop != Some(event.instructions) {
            for breakpoint in &self.breakpoints {
                let matches = if let Some(procedure) = &breakpoint.procedure {
                    event.operation.starts_with("CALL ")
                        && (event.procedure == *procedure || aliases.contains(procedure))
                } else {
                    event.source.line == breakpoint.line
                        && breakpoint
                            .source
                            .as_ref()
                            .is_some_and(|s| s == "*" || *s == event.source.name)
                        && self.breakpoint_location.as_ref() != Some(&location)
                };
                if matches {
                    self.reason = format!("breakpoint {}", breakpoint.id);
                    self.paused = true;
                    self.last_stop = Some(event.instructions);
                    self.breakpoint_location = Some(location);
                    return true;
                }
            }
        }
        if let Some(origin) = &self.origin {
            let changed = event.depth != origin.depth || event.source != origin.source;
            if event.instructions > origin.instructions
                && match self.mode {
                    DebugMode::Continue => false,
                    DebugMode::Instruction => true,
                    DebugMode::Step => changed,
                    DebugMode::Next => {
                        changed
                            && if origin.tail_call {
                                event.depth < origin.depth
                            } else {
                                event.depth <= origin.depth
                            }
                    }
                    DebugMode::Finish => event.depth < origin.depth,
                }
            {
                self.reason = format!("{:?}", self.mode).to_lowercase();
                self.paused = true;
                self.last_stop = Some(event.instructions);
                return true;
            }
        }
        false
    }
}
impl Vm {
    fn debug_source(&self, function: usize, pc: usize) -> crate::SourceSpan {
        self.functions
            .get(function)
            .and_then(|f| f.locations.get(pc))
            .cloned()
            .flatten()
            .or_else(|| {
                self.functions
                    .get(function)
                    .and_then(|f| f.locations.iter().flatten().next().cloned())
            })
            .unwrap_or_else(|| {
                self.source
                    .as_ref()
                    .map(|s| s.span(0, 0))
                    .unwrap_or_else(|| crate::SourceSpan::synthetic("<synthetic>", 0, 0, 1, 1))
            })
    }
    fn debug_procedure(&self, value: &Value) -> String {
        match value {
            Value::Primitive(name) => (*name).into(),
            _ => match self.heap.get(value) {
                Ok(Object::Closure { function, .. }) => {
                    let name = &self.functions[*function].name;
                    if name.is_empty() {
                        "lambda".into()
                    } else {
                        name.clone()
                    }
                }
                _ => self.debug_preview_value(value),
            },
        }
    }
    fn debug_scheduled(&self) -> Option<(&Value, Vec<&Value>, bool)> {
        if let Some((procedure, arguments)) = &self.pending {
            return Some((procedure, arguments.iter().collect(), false));
        }
        if let Some(Frame::Code {
            function,
            ip,
            stack,
            ..
        }) = self.frames.last()
        {
            if let Some(Op::Call(count, tail)) = self.functions[*function].code.get(*ip) {
                let first = stack.len().checked_sub(count + 1)?;
                let procedure = stack[first].first()?;
                return Some((
                    procedure,
                    stack[first + 1..]
                        .iter()
                        .filter_map(|b| b.first())
                        .collect(),
                    *tail,
                ));
            }
        }
        None
    }
    pub fn debug_event(&self) -> DebugEvent {
        let (function, pc) = self
            .diagnostic_frame
            .iter()
            .chain(self.frames.iter().rev())
            .find_map(|f| match f {
                Frame::Code { function, ip, .. } => Some((*function, *ip)),
                _ => None,
            })
            .unwrap_or((0, 0));
        let scheduled = self.debug_scheduled();
        let procedure = scheduled
            .as_ref()
            .map(|(p, _, _)| self.debug_procedure(p))
            .unwrap_or_else(|| {
                self.functions
                    .get(function)
                    .map(|f| f.name.clone())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| "<top-level>".into())
            });
        let operation = if scheduled.is_some() {
            format!("CALL {procedure}")
        } else {
            self.functions
                .get(function)
                .and_then(|f| f.code.get(pc))
                .map(|op| format!("{op:?}").to_uppercase())
                .unwrap_or_else(|| "DONE".into())
        };
        DebugEvent {
            instructions: self.stats.instructions,
            source: self.debug_source(function, pc),
            depth: self
                .frames
                .iter()
                .filter(|f| matches!(f, Frame::Code { .. }))
                .count(),
            pc,
            operation,
            procedure,
            tail_call: scheduled.is_some_and(|(_, _, tail)| tail),
        }
    }
    pub(super) fn debug_aliases(&self) -> Vec<String> {
        let Some((procedure, _, _)) = self.debug_scheduled() else {
            return Vec::new();
        };
        match self.heap.get(&self.global) {
            Ok(Object::Env { bindings, .. }) => bindings
                .iter()
                .filter_map(|(name, v)| (v.as_ref() == Some(procedure)).then_some(name.clone()))
                .take(256)
                .collect(),
            _ => Vec::new(),
        }
    }
    fn debug_local_name(&self, slot: &str) -> String {
        self.functions
            .iter()
            .rev()
            .find_map(|f| f.locals.get(slot))
            .cloned()
            .unwrap_or_else(|| slot.into())
    }
    fn debug_environments(&self, env: &Value) -> Vec<BTreeMap<String, String>> {
        let mut result = Vec::new();
        let mut current = Some(env.clone());
        for _ in 0..16 {
            let Some(env) = current.take() else {
                break;
            };
            if env == self.global {
                break;
            }
            let Ok(Object::Env { parent, bindings }) = self.heap.get(&env) else {
                break;
            };
            result.push(
                bindings
                    .iter()
                    .take(64)
                    .map(|(name, value)| {
                        (
                            self.debug_local_name(name),
                            value
                                .as_ref()
                                .map(|v| self.debug_preview_value(v))
                                .unwrap_or_else(|| "#<uninitialized>".into()),
                        )
                    })
                    .collect(),
            );
            current = parent.clone();
        }
        result
    }
    pub fn debug_snapshot(&self, failure: Option<&Error>) -> DebugSnapshot {
        let mut frames = Vec::new();
        for frame in self.diagnostic_frame.iter().chain(self.frames.iter().rev()) {
            if let Frame::Code {
                function,
                ip,
                env,
                stack,
            } = frame
            {
                if frames.len() == 64 {
                    break;
                }
                frames.push(DebugFrame {
                    index: frames.len(),
                    pc: *ip,
                    procedure: if self.functions[*function].name.is_empty() {
                        "<top-level>".into()
                    } else {
                        self.functions[*function].name.clone()
                    },
                    source: self.debug_source(*function, *ip),
                    environments: self.debug_environments(env),
                    operands: stack
                        .iter()
                        .take(64)
                        .flat_map(|b| b.iter().take(16))
                        .map(|v| self.debug_preview_value(v))
                        .collect(),
                });
            }
        }
        let mut globals = BTreeMap::new();
        if let Ok(Object::Env { bindings, .. }) = self.heap.get(&self.global) {
            for (name, value) in bindings
                .iter()
                .filter(|(n, _)| !n.starts_with('\0'))
                .take(1024)
            {
                if let Some(value) = value {
                    globals.insert(name.clone(), self.debug_preview_value(value));
                }
            }
        }
        for (name, binding) in self.realm.interaction_imports() {
            if globals.len() >= 1024 {
                break;
            }
            if !binding.syntax {
                let value = if binding.canonical.starts_with('\0') {
                    self.lookup(&self.global, &binding.canonical)
                } else {
                    self.standard_procedure(&binding.canonical)
                };
                if let Ok(value) = value {
                    globals.insert(name.clone(), self.debug_preview_value(&value));
                }
            }
        }
        let scheduled = self.debug_scheduled();
        #[cfg(feature = "std")]
        let pending = self.host_wait.as_ref().map_or_else(
            || String::from("none"),
            |token| format!("remaining-nanos={}", token.remaining().as_nanos()),
        );
        #[cfg(not(feature = "std"))]
        let pending = String::from("none");
        DebugSnapshot {
            event: self.debug_event(),
            frames,
            globals,
            scheduled_procedure: scheduled
                .as_ref()
                .map(|(p, _, _)| self.debug_procedure(p))
                .unwrap_or_else(|| "none".into()),
            arguments: scheduled
                .map(|(_, a, _)| {
                    a.into_iter()
                        .take(64)
                        .map(|v| self.debug_preview_value(v))
                        .collect()
                })
                .unwrap_or_default(),
            failure: failure.map(ToString::to_string).unwrap_or_default(),
            pending,
            instructions: self.stats.instructions,
            budget_remaining: self
                .limits
                .instructions
                .saturating_sub(self.stats.instructions),
            max_frames: self.stats.max_frames,
            handlers: self
                .dynamic
                .iter()
                .filter(|d| matches!(d.kind, DynamicKind::Handler(_)))
                .count(),
            winds: self
                .dynamic
                .iter()
                .filter(|d| matches!(d.kind, DynamicKind::Wind { .. }))
                .count(),
            truncated: self.frames.len() > 64,
        }
    }
    fn debug_preview_value(&self, value: &Value) -> String {
        fn render(
            vm: &Vm,
            value: &Value,
            depth: usize,
            seen: &mut BTreeSet<usize>,
            work: &mut usize,
            out: &mut String,
        ) {
            if *work >= 64 || out.len() >= 480 || depth >= 16 {
                out.push_str("...");
                return;
            }
            *work += 1;
            match value {
                Value::Object(id) => {
                    if !seen.insert(*id) {
                        out.push_str(&format!("#<ref:{id}>"));
                        return;
                    }
                    match vm.heap.get(value) {
                        Ok(Object::String(chars, _)) => {
                            out.push('"');
                            for c in chars.iter().take(96) {
                                for c in c.escape_default() {
                                    out.push(c);
                                }
                            }
                            if chars.len() > 96 {
                                out.push_str("...");
                            }
                            out.push('"');
                        }
                        Ok(Object::Number(Number::Exact(n)))
                            if n.numer().bits().max(n.denom().bits()) > 1024 =>
                        {
                            out.push_str(&format!(
                                "#<number bits={}/{}>",
                                n.numer().bits(),
                                n.denom().bits()
                            ))
                        }
                        Ok(Object::Pair(a, b, _)) => {
                            out.push('(');
                            render(vm, a, depth + 1, seen, work, out);
                            out.push_str(" . ");
                            render(vm, b, depth + 1, seen, work, out);
                            out.push(')');
                        }
                        Ok(Object::Vector(values, _)) => {
                            out.push_str("#(");
                            for v in values.iter().take(8) {
                                render(vm, v, depth + 1, seen, work, out);
                                out.push(' ');
                            }
                            if values.len() > 8 {
                                out.push_str("...");
                            }
                            out.push(')');
                        }
                        Ok(Object::Closure { .. } | Object::CaseClosure(_) | Object::Native(_)) => {
                            out.push_str("#<procedure>")
                        }
                        Ok(Object::Hashtable(t)) => {
                            out.push_str(&format!("#<hashtable size={}>", t.debug_entries().len()))
                        }
                        Ok(Object::Bytevector(bytes, _)) => {
                            out.push_str(&format!("#<bytevector length={}>", bytes.len()))
                        }
                        Ok(Object::Number(n)) => out.push_str(&n.write()),
                        Ok(Object::Port(p)) => out.push_str(if p.closed {
                            "#<closed-port>"
                        } else {
                            "#<port>"
                        }),
                        Ok(_) => out.push_str("#<object>"),
                        Err(_) => out.push_str("#<expired>"),
                    }
                }
                _ => out.push_str(
                    &vm.render(value, false)
                        .unwrap_or_else(|_| "#<unavailable>".into()),
                ),
            }
        }
        let mut out = String::new();
        render(self, value, 0, &mut BTreeSet::new(), &mut 0, &mut out);
        if out.len() > 512 {
            let mut at = 509;
            while !out.is_char_boundary(at) {
                at -= 1;
            }
            out.truncate(at);
            out.push_str("...");
        }
        out
    }
    pub fn debug_preview(&self, value: &crate::Root) -> Result<String> {
        Ok(self.debug_preview_value(&self.roots.get(value)?))
    }
    pub fn inspect(&self, name: &str, frame: usize) -> Result<String> {
        let env = self
            .frames
            .iter()
            .rev()
            .filter_map(|f| match f {
                Frame::Code { env, .. } => Some(env),
                _ => None,
            })
            .nth(frame)
            .unwrap_or(&self.global);
        let slots = self
            .functions
            .iter()
            .rev()
            .flat_map(|f| f.locals.iter())
            .filter(|(_, n)| n.as_str() == name)
            .map(|(s, _)| s);
        let mut value = self.lookup(env, name).ok();
        for slot in slots {
            if value.is_some() {
                break;
            }
            value = self.lookup(env, slot).ok();
        }
        if value.is_none() {
            for (local, binding) in self.realm.interaction_imports() {
                if local == name {
                    value = self.standard_procedure(&binding.canonical).ok();
                }
            }
        }
        let value =
            value.ok_or_else(|| Error::new(ErrorKind::Unbound, "Variable does not exist"))?;
        let kind = match self.heap.get(&value) {
            Ok(Object::Number(Number::Exact(n))) if n.is_integer() => "Int",
            Ok(Object::Closure { .. }) => "procedure",
            _ => "Value",
        };
        let mut out = format!("value: #1 {kind} {}\n", self.debug_preview_value(&value));
        match self.heap.get(&value) {
            Ok(Object::Closure { env, .. }) => {
                for scope in self.debug_environments(env) {
                    for (n, v) in scope {
                        out.push_str(&format!("  {n} = {v}\n"));
                    }
                }
            }
            Ok(Object::Hashtable(t)) => {
                for (i, (_, key, value)) in t.debug_entries().iter().take(16).enumerate() {
                    out.push_str(&format!(
                        "  key[{i}] = {} value[{i}] = {}\n",
                        self.debug_preview_value(key),
                        self.debug_preview_value(value)
                    ));
                }
            }
            _ => {}
        }
        if out.len() > 16384 {
            let mut boundary = 16384;
            while !out.is_char_boundary(boundary) {
                boundary -= 1;
            }
            out.truncate(boundary);
        }
        Ok(out)
    }
    pub fn disassemble(&self, name: &str) -> Result<Vec<String>> {
        let selected = if name.is_empty() {
            self.frames.iter().rev().find_map(|f| match f {
                Frame::Code { function, .. } => Some(*function),
                _ => None,
            })
        } else {
            self.lookup(&self.global, name)
                .ok()
                .and_then(|v| match self.heap.get(&v) {
                    Ok(Object::Closure { function, .. }) => Some(*function),
                    _ => None,
                })
        };
        let selected = selected
            .or_else(|| self.functions.len().checked_sub(1))
            .ok_or_else(|| Error::new(ErrorKind::State, "No compiled code"))?;
        let function = &self.functions[selected];
        let parameters = function
            .params
            .iter()
            .map(|slot| self.debug_local_name(slot))
            .collect::<Vec<_>>()
            .join(", ");
        let mut rows = vec![format!(
            "procedure={} parameters=[{parameters}]",
            function.name
        )];
        rows.extend(function.code.iter().take(4096).enumerate().map(|(pc, op)| {
            format!(
                "{pc:04} {} {}",
                self.debug_source(selected, pc),
                format!("{op:?}").to_uppercase()
            )
        }));
        Ok(rows)
    }
}
