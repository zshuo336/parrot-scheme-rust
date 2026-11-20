use super::*;
use parrot_scheme_rust::{
    DebugMode, DebugSnapshot, DebugTrace, Engine, EngineConfig, FiberState, Interaction,
};
use std::collections::{BTreeMap, VecDeque};
fn stream_error(cause: Box<dyn std::error::Error + Send + Sync>) -> Error {
    let mut error = Error::new(ErrorKind::Io, "Standard stream operation failed");
    error.cause = Some(Arc::from(cause));
    error
}

struct Repl {
    engine: Engine,
    session: Interaction,
    host: Arc<dyn HostIo>,
    prompts: bool,
    buffered: String,
    ordinal: u64,
    selected_frame: usize,
    budget: u64,
    failures: usize,
    exit_status: Option<i32>,
    quit: bool,
    history: VecDeque<String>,
    sources: BTreeMap<String, String>,
    #[cfg(unix)]
    interrupt: Option<signal_hook::SigId>,
}
pub(super) fn run(libraries: &[PathBuf], host: Arc<dyn HostIo>, prompts: bool) -> Result<i32> {
    let mut sources = Vec::new();
    let mut seen = BTreeSet::new();
    for library in libraries {
        let path = library.canonicalize().map_err(Error::host)?;
        if !seen.insert(path.clone()) {
            return Err(Error::new(ErrorKind::Library, "Duplicate library file"));
        }
        sources.push(read_source(&path)?);
    }
    let mut engine = Engine::new(EngineConfig {
        limits: Limits {
            instructions: 10_000_000,
            ..Default::default()
        },
        library_sources: sources,
        host_io: Some(host.clone()),
        ..Default::default()
    });
    let session = engine.interaction()?;
    let mut repl = Repl {
        engine,
        session,
        host,
        prompts,
        buffered: String::new(),
        ordinal: 0,
        selected_frame: 0,
        budget: 10_000_000,
        failures: 0,
        exit_status: None,
        quit: false,
        history: VecDeque::new(),
        sources: BTreeMap::new(),
        #[cfg(unix)]
        interrupt: None,
    };
    repl.run()
}
impl Repl {
    fn output(&self, text: &str) -> Result<()> {
        self.host
            .write(HostStream::Output, text.as_bytes())
            .map_err(stream_error)?;
        self.host.flush(HostStream::Output).map_err(stream_error)
    }
    fn report(&mut self, error: Error) -> Result<()> {
        self.failures += 1;
        self.host
            .write(
                HostStream::Error,
                format!("{error} [{}]\n", error.kind.code()).as_bytes(),
            )
            .map_err(stream_error)?;
        self.host.flush(HostStream::Error).map_err(stream_error)
    }
    fn run(&mut self) -> Result<i32> {
        if self.prompts {
            self.output("parrot-scheme-rust REPL  (:help)\n")?;
        }
        while !self.quit {
            if self.prompts {
                self.output(if !self.buffered.is_empty() {
                    "...> "
                } else if self.session.paused()? {
                    "debug> "
                } else {
                    "scheme> "
                })?;
            }
            let Some(line) = self.session.read_line()? else {
                if !self.buffered.is_empty() {
                    self.report(Error::new(ErrorKind::Reader, "输入结束，但表达式尚未闭合"))?;
                }
                break;
            };
            let result = if line.trim() == ":abort"
                || self.buffered.is_empty() && line.trim_start().starts_with(':')
            {
                self.command(line.trim_start().trim_start_matches(':'))
            } else {
                self.expression(&line)
            };
            if let Err(error) = result {
                self.report(error)?;
            }
        }
        self.session.close()?;
        Ok(self
            .exit_status
            .unwrap_or(if self.prompts || self.failures == 0 {
                0
            } else {
                1
            }))
    }
    fn expression(&mut self, line: &str) -> Result<()> {
        if !self.session.is_terminal()? {
            return Err(Error::new(ErrorKind::State, "当前表达式已暂停"));
        }
        if self.buffered.is_empty() {
            self.ordinal += 1;
        }
        self.buffered.push_str(line);
        self.buffered.push('\n');
        if self.buffered.len() > MAX_SOURCE {
            self.buffered.clear();
            return Err(Error::new(ErrorKind::Resource, "表达式超过1MiB上限"));
        }
        match parrot_scheme_rust::read(&self.buffered, &Limits::default()) {
            Err(error) if error.incomplete => return Ok(()),
            Err(error) => {
                self.buffered.clear();
                return Err(error);
            }
            Ok(forms) if forms.is_empty() => {
                self.buffered.clear();
                return Ok(());
            }
            Ok(_) => {}
        }
        let source = std::mem::take(&mut self.buffered);
        self.evaluate(format!("<repl-{}>", self.ordinal), source, false)
    }
    fn evaluate(&mut self, name: String, source: String, debug: bool) -> Result<()> {
        if !self.session.is_terminal()? {
            return Err(Error::new(ErrorKind::State, "先完成或取消当前表达式"));
        }
        if self.history.len() == 256 {
            self.history.pop_front();
        }
        if self.sources.len() == 256 {
            if let Some(old) = self.sources.keys().next().cloned() {
                self.sources.remove(&old);
            }
        }
        self.history.push_back(format!("{name} {}", source.trim()));
        self.sources.insert(name.clone(), source.clone());
        self.selected_frame = 0;
        self.session.start(&name, &source)?;
        #[cfg(unix)]
        {
            let next = signal_hook::flag::register(
                signal_hook::consts::SIGINT,
                self.session.cancellation()?.shared_flag(),
            )
            .map_err(Error::host)?;
            if let Some(old) = self.interrupt.replace(next) {
                signal_hook::low_level::unregister(old);
            }
        }
        if debug {
            self.session.with_debugger(|d| d.pause())?;
        }
        self.pump()
    }
    fn pump(&mut self) -> Result<()> {
        while !self.session.is_terminal()? && !self.session.paused()? {
            if self.session.pump(4096)? == FiberState::Waiting {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
        if self.session.paused()? {
            self.output(&format!(
                "暂停: {} {}\n",
                self.session.with_debugger(|d| d.reason().to_string())?,
                self.session.event()?
            ))?;
        } else {
            let result = self.session.result()?;
            if let Some(status) = result.exit_status {
                self.exit_status = Some(status);
                self.quit = true;
            }
            for value in result.values {
                self.output(&format!("{value}\n"))?;
            }
        }
        Ok(())
    }
    fn resume(&mut self, mode: DebugMode) -> Result<()> {
        if self.session.is_terminal()? {
            return Err(Error::new(ErrorKind::State, "没有暂停的表达式"));
        }
        self.selected_frame = 0;
        self.session.resume(mode)?;
        self.pump()
    }
    fn backtrace(&self, snapshot: &DebugSnapshot) -> Result<()> {
        for frame in &snapshot.frames {
            self.output(&format!(
                "#{} {} {} pc={}\n",
                frame.index, frame.procedure, frame.source, frame.pc
            ))?;
        }
        Ok(())
    }
    fn command(&mut self, text: &str) -> Result<()> {
        let (command, argument) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
        let argument = argument.trim();
        let invalid = |message: &str| Error::new(ErrorKind::Range, message);
        match command {
            "q"|"quit" => self.quit=true,
            "help" => self.output(":load :debug :continue :step :next :finish :istep :cancel :break :delete :bt :frame :locals :print :inspect :args :globals :macros :state :bytecode :source :error :trace :history :budget :reset :quit\n")?,
            "abort" => self.buffered.clear(),
            "reset" => {
                self.session.close()?; self.session=self.engine.interaction()?; self.session.budget(self.budget)?;
                self.selected_frame=0; self.buffered.clear(); self.sources.clear(); self.output("会话已重置\n")?;
            },
            "load" => { let path=Path::new(argument).canonicalize().map_err(Error::host)?; self.evaluate(path.to_string_lossy().into(),read_source(&path)?,false)?; },
            "debug" => { if argument.is_empty() { return Err(invalid("缺少 Scheme 表达式")); } self.ordinal+=1; self.evaluate(format!("<repl-{}>",self.ordinal),argument.into(),true)?; },
            "c"|"continue" => self.resume(DebugMode::Continue)?,
            "s"|"step" => self.resume(DebugMode::Step)?,
            "n"|"next" => self.resume(DebugMode::Next)?,
            "finish" => self.resume(DebugMode::Finish)?,
            "istep" => self.resume(DebugMode::Instruction)?,
            "cancel" => {
                self.buffered.clear(); if !self.session.is_terminal()? { self.session.cancel()?; self.session.resume(DebugMode::Continue)?; self.pump()?; }
            },
            "b"|"break" => {
                let id=if let Some((source,line))=argument.rsplit_once(':') {
                    let line=line.parse().map_err(|_|invalid("行号无效"))?;
                    self.session.with_debugger(|d|d.break_at(source,line))??
                } else if let Ok(line)=argument.parse() {
                    let source=self.session.event()?.source.name;
                    self.session.with_debugger(|d|d.break_at(&source,line))??
                } else { self.session.with_debugger(|d|d.break_procedure(argument))?? };
                self.output(&format!("断点 {id}\n"))?;
            },
            "breakpoints" => {
                for breakpoint in self.session.with_debugger(|d|d.breakpoints().to_vec())? { self.output(&format!("{breakpoint:?}\n"))?; }
            },
            "delete" => {
                if argument=="all" { self.session.with_debugger(|d|d.clear_breakpoints())?; }
                else { let id=argument.parse().map_err(|_|invalid("断点编号无效"))?; if !self.session.with_debugger(|d|d.delete(id))? { return Err(invalid("断点不存在")); } }
            },
            "bt"|"backtrace" => self.backtrace(&self.session.snapshot()?)?,
            "frame" => {
                let index=argument.parse::<usize>().map_err(|_|invalid("没有对应调用帧，使用 :bt"))?;
                if index>=self.session.snapshot()?.frames.len() { return Err(invalid("没有对应调用帧，使用 :bt")); }
                self.selected_frame=index; self.output(&format!("frame={index}\n"))?;
            },
            "locals"|"stack" => {
                let snapshot=self.session.snapshot()?;
                let frame=snapshot.frames.get(self.selected_frame).ok_or_else(||invalid("没有对应调用帧，使用 :bt"))?;
                if command=="locals" { for (depth,scope) in frame.environments.iter().enumerate() { self.output(&format!("scope={depth}\n"))?; for (name,value) in scope { self.output(&format!("  {name} = {value}\n"))?; } } }
                else { for (index,value) in frame.operands.iter().enumerate() { self.output(&format!("{index} {value}\n"))?; } }
            },
            "p"|"print" => {
                let snapshot=self.session.snapshot()?;
                let value=snapshot.frames.get(self.selected_frame).and_then(|f|f.environments.iter().find_map(|s|s.get(argument))).or_else(||snapshot.globals.get(argument)).ok_or_else(||invalid("变量不存在"))?;
                self.output(&format!("{argument} = {value}\n"))?;
            },
            "inspect" => self.output(&self.session.inspect(argument,self.selected_frame)?)?,
            "args" => { let snapshot=self.session.snapshot()?; self.output(&format!("scheduled={}\n",snapshot.scheduled_procedure))?; for (i,v) in snapshot.arguments.iter().enumerate() { self.output(&format!("{i} = {v}\n"))?; } },
            "globals" => { for (n,v) in self.session.snapshot()?.globals { if n.contains(argument) { self.output(&format!("{n} = {v}\n"))?; } } },
            "macros" => { for n in self.session.syntax_bindings()? { if n.contains(argument) { self.output(&format!("{n}\n"))?; } } },
            "state"|"stats" => { let s=self.session.snapshot()?; self.output(&format!("state={:?} paused={}\ninstructions={} budget-remaining={} max-frames={}\nframes={} handlers={} dynamic-winds={} pending={}\n{}\nscheduled={} arguments={:?}\n",self.session.state()?,self.session.paused()?,s.instructions,s.budget_remaining,s.max_frames,s.frames.len(),s.handlers,s.winds,s.pending,s.event,s.scheduled_procedure,s.arguments))?; },
            "bytecode" => { for row in self.session.disassemble(argument)? { self.output(&format!("{row}\n"))?; } },
            "source" => { let event=self.session.event()?; let source=self.sources.get(&event.source.name).ok_or_else(||invalid("源码不在最近输入中"))?; for (i,line) in source.lines().enumerate() { if (i+1).abs_diff(event.source.line)<=3 { self.output(&format!("{}{} {line}\n",if i+1==event.source.line { "> " } else { "  " },i+1))?; } } },
            "error" => { let snapshot=self.session.snapshot()?; self.output(&format!("{}\n",snapshot.failure))?; self.backtrace(&snapshot)?; },
            "trace" => match argument {
                "on"|"calls" => self.session.with_debugger(|d|d.trace(DebugTrace::Calls))?,
                "instructions" => self.session.with_debugger(|d|d.trace(DebugTrace::Instructions))?,
                "off" => self.session.with_debugger(|d|d.trace(DebugTrace::Off))?,
                "clear" => self.session.with_debugger(|d|d.clear_history())?,
                "show" => { for event in self.session.with_debugger(|d|d.history().clone())? { self.output(&format!("{event}\n"))?; } },
                _ => return Err(invalid(":trace calls|instructions|off|show|clear")),
            },
            "history" => { for entry in &self.history { self.output(&format!("{entry}\n"))?; } },
            "budget" => {
                if !argument.is_empty() { let budget=argument.parse::<u64>().map_err(|_|invalid("预算无效"))?; if !(1..=1_000_000_000).contains(&budget) { return Err(invalid("Budget must be 1..1000000000")); } self.session.budget(budget)?; self.budget=budget; }
                self.output(&format!("instruction-budget={}\n",self.budget))?;
            },
            _ => return Err(invalid("未知命令，使用 :help")),
        }
        Ok(())
    }
}
impl Drop for Repl {
    fn drop(&mut self) {
        #[cfg(unix)]
        if let Some(id) = self.interrupt.take() {
            signal_hook::low_level::unregister(id);
        }
    }
}
