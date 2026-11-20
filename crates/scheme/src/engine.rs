use crate::{
    Cancellation, Clock, Error, ErrorKind, Evaluation, FileSystem, HostIo, Limits, NativeLibrary,
    PendingToken, Result, RunState, Statistics, Vm,
};
use alloc::{
    rc::{Rc, Weak},
    string::String,
    sync::Arc,
    vec::Vec,
};
use core::{cell::RefCell, time::Duration};
#[cfg(test)]
mod tests;

#[derive(Clone, Default)]
pub struct EngineConfig {
    pub limits: Limits,
    pub library_sources: Vec<String>,
    pub named_library_sources: Vec<(String, String)>,
    pub native_libraries: Vec<NativeLibrary>,
    pub host_io: Option<Arc<dyn HostIo>>,
    pub filesystem: Option<Arc<dyn FileSystem>>,
    pub clock: Option<Arc<dyn Clock>>,
}
impl EngineConfig {
    pub(crate) fn vm(&self) -> Result<Vm> {
        let mut vm = Vm::new(self.limits.clone())?;
        vm.set_host_io(self.host_io.clone())?;
        vm.set_filesystem(self.filesystem.clone())?;
        if let Some(clock) = &self.clock {
            vm.set_clock(clock.clone())?;
        }
        for source in &self.library_sources {
            vm.add_library_source(source)?;
        }
        for (name, source) in &self.named_library_sources {
            vm.add_library_source_named(name, source)?;
        }
        for library in &self.native_libraries {
            vm.add_native_library(library.clone())?;
        }
        Ok(vm)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FiberState {
    Ready,
    Running,
    Waiting,
    Succeeded,
    Failed,
    Cancelled,
}
impl FiberState {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Succeeded | Self::Failed | Self::Cancelled)
    }
}
struct Execution {
    closed: bool,
    vm: Vm,
    state: FiberState,
    outcome: Option<Result<Evaluation>>,
}
impl Execution {
    fn fail(&mut self, error: Error) -> Error {
        self.state = if error.kind == ErrorKind::Cancelled {
            FiberState::Cancelled
        } else {
            FiberState::Failed
        };
        self.outcome = Some(Err(error.clone()));
        error
    }
    fn close(&mut self) -> Result<()> {
        self.closed = true;
        if self.state.is_terminal() {
            return self.vm.close_interaction();
        }
        self.vm.cancel();
        let termination = match self.vm.run_slice(1) {
            Err(error) => {
                let clean = error.kind == ErrorKind::Cancelled && error.suppressed.is_empty();
                let error = self.fail(error);
                if clean { Ok(()) } else { Err(error) }
            }
            _ => Err(self.fail(Error::new(
                ErrorKind::State,
                "Cancelled Fiber did not terminate",
            ))),
        };
        let cleanup = self.vm.close_interaction();
        termination.and(cleanup)
    }
}
/// Fiber 只能由所属调度线程操作；跨线程取消使用 Cancellation。
///
/// ```compile_fail
/// use parrot_scheme_rust::Engine;
/// let mut engine = Engine::default();
/// let fiber = engine.start("42").unwrap();
/// std::thread::spawn(move || fiber.run_slice(1));
/// ```
pub struct Fiber {
    execution: Rc<RefCell<Execution>>,
    cancellation: Cancellation,
}
impl Fiber {
    pub fn state(&self) -> FiberState {
        self.execution.borrow().state
    }
    pub fn is_terminal(&self) -> bool {
        self.state().is_terminal()
    }
    pub fn cancellation(&self) -> Cancellation {
        self.cancellation.clone()
    }
    pub fn cancel(&self) {
        self.cancellation.cancel();
    }
    pub fn statistics(&self) -> Statistics {
        self.execution.borrow().vm.statistics().clone()
    }
    pub fn pending_operation(&self) -> Option<PendingToken> {
        self.execution.borrow().vm.pending_operation()
    }
    pub fn cleanup_failures(&self) -> Vec<Error> {
        self.execution.borrow().vm.cleanup_failures().to_vec()
    }
    pub fn result(&self) -> Result<Evaluation> {
        crate::native::check_entry()?;
        self.execution
            .borrow()
            .outcome
            .clone()
            .unwrap_or_else(|| Err(Error::new(ErrorKind::State, "Fiber is not terminal")))
    }
    pub fn run_slice(&self, budget: u64) -> Result<FiberState> {
        crate::native::check_entry()?;
        if budget == 0 {
            return Err(Error::new(ErrorKind::Range, "Slice must be positive"));
        }
        let mut execution = self
            .execution
            .try_borrow_mut()
            .map_err(|_| Error::new(ErrorKind::State, "Recursive Fiber dispatch"))?;
        if execution.state.is_terminal() {
            return Ok(execution.state);
        }
        execution.state = FiberState::Running;
        match execution.vm.run_slice(budget) {
            Ok(RunState::Yielded) => execution.state = FiberState::Ready,
            Ok(RunState::Waiting { .. }) => execution.state = FiberState::Waiting,
            Ok(RunState::Complete(result)) => {
                execution.state = FiberState::Succeeded;
                execution.outcome = Some(Ok(result));
            }
            Err(error) => return Err(execution.fail(error)),
        }
        Ok(execution.state)
    }
    pub fn close(&self) -> Result<()> {
        crate::native::check_entry()?;
        self.execution
            .try_borrow_mut()
            .map_err(|_| Error::new(ErrorKind::State, "Cannot close running Fiber"))?
            .close()
    }
}
impl Drop for Fiber {
    fn drop(&mut self) {
        if let Ok(mut execution) = self.execution.try_borrow_mut() {
            let _ = execution.close();
        }
    }
}
/// 独占调度器管理最多四个同时活跃的 Fiber。编译失败不消耗执行槽位。
///
/// ```compile_fail
/// use parrot_scheme_rust::Engine;
/// let engine = Engine::default();
/// std::thread::spawn(move || drop(engine));
/// ```
#[derive(Default)]
pub struct Engine {
    identity: Arc<()>,
    config: EngineConfig,
    fibers: Vec<Weak<RefCell<Execution>>>,
    interactions: Vec<Weak<RefCell<Execution>>>,
    closed: bool,
}
impl Engine {
    pub fn new(config: EngineConfig) -> Self {
        Self {
            config,
            identity: Arc::new(()),
            fibers: Vec::new(),
            interactions: Vec::new(),
            closed: false,
        }
    }
    pub fn is_closed(&self) -> bool {
        self.closed
    }
    pub fn start(&mut self, source: &str) -> Result<Fiber> {
        self.start_with(
            source,
            self.config.limits.instructions,
            Cancellation::default(),
            alloc::vec!["embedded.ss".into()],
        )
    }
    pub fn start_named(&mut self, name: &str, source: &str) -> Result<Fiber> {
        self.start_with(
            source,
            self.config.limits.instructions,
            Cancellation::default(),
            alloc::vec![name.into()],
        )
    }
    pub fn start_with(
        &mut self,
        source: &str,
        budget: u64,
        cancellation: Cancellation,
        arguments: Vec<String>,
    ) -> Result<Fiber> {
        crate::native::check_entry()?;
        if self.closed {
            return Err(Error::new(ErrorKind::State, "Engine is closed"));
        }
        self.fibers.retain(|fiber| {
            fiber
                .upgrade()
                .is_some_and(|fiber| !fiber.borrow().state.is_terminal())
        });
        if self.fibers.len() >= 4 {
            return Err(Error::new(
                ErrorKind::State,
                "Engine live Fiber limit exceeded",
            ));
        }
        let mut config = self.config.clone();
        config.limits.instructions = budget;
        let mut vm = config.vm()?;
        let name = arguments
            .first()
            .cloned()
            .unwrap_or_else(|| "embedded.ss".into());
        vm.set_command_line(arguments)?;
        vm.set_cancellation(cancellation.clone())?;
        vm.operation_identity.engine = self.identity.clone();
        vm.start_named(&name, source)?;
        let execution = Rc::new(RefCell::new(Execution {
            closed: false,
            vm,
            state: FiberState::Ready,
            outcome: None,
        }));
        self.fibers.push(Rc::downgrade(&execution));
        Ok(Fiber {
            execution,
            cancellation,
        })
    }
    pub fn evaluate(&mut self, source: &str) -> Result<Evaluation> {
        let fiber = self.start(source)?;
        while !fiber.is_terminal() {
            if crate::ThreadInterrupt::current().is_interrupted() {
                fiber.cancel();
            }
            if fiber.run_slice(4096)? == FiberState::Waiting {
                if let Some(token) = fiber.pending_operation() {
                    token.wait();
                }
            }
        }
        fiber.result()
    }
    pub fn evaluate_named(&mut self, name: &str, source: &str) -> Result<Evaluation> {
        let fiber = self.start_named(name, source)?;
        while !fiber.is_terminal() {
            if crate::ThreadInterrupt::current().is_interrupted() {
                fiber.cancel();
            }
            if fiber.run_slice(4096)? == FiberState::Waiting {
                if let Some(token) = fiber.pending_operation() {
                    token.wait();
                }
            }
        }
        fiber.result()
    }
    pub fn interaction(&mut self) -> Result<Interaction> {
        crate::native::check_entry()?;
        if self.closed {
            return Err(Error::new(ErrorKind::State, "Engine is closed"));
        }
        let mut vm = self.config.vm()?;
        vm.enable_interaction()?;
        vm.operation_identity.engine = self.identity.clone();
        let execution = Rc::new(RefCell::new(Execution {
            closed: false,
            vm,
            state: FiberState::Succeeded,
            outcome: None,
        }));
        self.interactions.retain(|s| s.strong_count() != 0);
        self.interactions.push(Rc::downgrade(&execution));
        Ok(Interaction { execution })
    }
    /// 只观察就绪状态，不派发语言代码、不运行资源清理。
    pub fn await_work(&self, maximum: Duration) -> Result<bool> {
        crate::native::check_entry()?;
        if self.closed {
            return Err(Error::new(ErrorKind::State, "Engine is closed"));
        }
        if maximum.as_nanos() > (i64::MAX / 4) as u128 {
            return Err(Error::new(
                ErrorKind::Range,
                "Wait duration exceeds monotonic clock range",
            ));
        }
        let started = std::time::Instant::now();
        loop {
            if crate::ThreadInterrupt::current().take() {
                return Err(Error::new(ErrorKind::Interrupted, "Owner wait interrupted"));
            }
            let mut active = false;
            let mut nearest = maximum.saturating_sub(started.elapsed());
            for fiber in self.fibers.iter().filter_map(Weak::upgrade) {
                let fiber = fiber.borrow();
                if fiber.state.is_terminal() {
                    continue;
                }
                active = true;
                if fiber.state == FiberState::Ready || fiber.vm.cancellation.is_cancelled() {
                    return Ok(true);
                }
                if let Some(token) = &fiber.vm.host_wait {
                    if token.ready() {
                        return Ok(true);
                    }
                    nearest = nearest.min(token.remaining());
                }
            }
            if !active || started.elapsed() >= maximum {
                return Ok(false);
            }
            std::thread::sleep(nearest.min(Duration::from_millis(1)));
        }
    }
    pub fn close(&mut self) -> Result<()> {
        crate::native::check_entry()?;
        if self.closed {
            return Ok(());
        }
        self.closed = true;
        let mut failure: Option<Error> = None;
        for fiber in self
            .fibers
            .drain(..)
            .chain(self.interactions.drain(..))
            .filter_map(|fiber| fiber.upgrade())
        {
            if let Err(mut error) = fiber.borrow_mut().close() {
                failure = Some(match failure {
                    None => error,
                    Some(mut first)
                        if first.kind == ErrorKind::Fatal || error.kind != ErrorKind::Fatal =>
                    {
                        first.suppressed.push(error);
                        first
                    }
                    Some(first) => {
                        error.suppressed.push(first);
                        error
                    }
                });
            }
        }
        failure.map_or(Ok(()), Err)
    }
}
/// 同一 owner 上的持久交互环境；关闭 Engine 同时关闭其全部会话。
pub struct Interaction {
    execution: Rc<RefCell<Execution>>,
}
impl Interaction {
    fn access(&self) -> Result<core::cell::RefMut<'_, Execution>> {
        crate::native::check_entry()?;
        let state = self
            .execution
            .try_borrow_mut()
            .map_err(|_| Error::new(ErrorKind::State, "Recursive interaction dispatch"))?;
        if state.closed {
            return Err(Error::new(ErrorKind::State, "Interaction is closed"));
        }
        Ok(state)
    }
    pub fn start(&self, name: &str, source: &str) -> Result<()> {
        let mut state = self.access()?;
        if state.vm.is_running() {
            return Err(Error::new(
                ErrorKind::State,
                "Interaction is already running",
            ));
        }
        state.outcome = None;
        match state.vm.start_named(name, source) {
            Ok(()) => {
                state.state = FiberState::Ready;
                Ok(())
            }
            Err(error) => Err(state.fail(error)),
        }
    }
    pub fn state(&self) -> Result<FiberState> {
        Ok(self.access()?.state)
    }
    pub fn is_terminal(&self) -> Result<bool> {
        Ok(self.state()?.is_terminal())
    }
    pub fn cancellation(&self) -> Result<Cancellation> {
        Ok(self.access()?.vm.cancellation.clone())
    }
    pub fn cancel(&self) -> Result<()> {
        self.access()?.vm.cancel();
        Ok(())
    }
    pub fn budget(&self, budget: u64) -> Result<()> {
        self.access()?.vm.set_instruction_budget(budget)
    }
    pub fn read_line(&self) -> Result<Option<String>> {
        self.access()?.vm.interaction_read_line()
    }
    pub fn syntax_bindings(&self) -> Result<Vec<String>> {
        Ok(self.access()?.vm.syntax_bindings())
    }
    pub fn with_debugger<T>(&self, operation: impl FnOnce(&mut crate::Debugger) -> T) -> Result<T> {
        Ok(operation(&mut self.access()?.vm.debugger))
    }
    pub fn paused(&self) -> Result<bool> {
        Ok(self.access()?.vm.debugger.paused())
    }
    pub fn event(&self) -> Result<crate::DebugEvent> {
        Ok(self.access()?.vm.debug_event())
    }
    pub fn resume(&self, mode: crate::DebugMode) -> Result<()> {
        let mut state = self.access()?;
        let event = state.vm.debug_event();
        state.vm.debugger.resume(mode, event);
        Ok(())
    }
    pub fn snapshot(&self) -> Result<crate::DebugSnapshot> {
        let state = self.access()?;
        Ok(state
            .vm
            .debugger
            .failure_snapshot()
            .cloned()
            .unwrap_or_else(|| state.vm.debug_snapshot(None)))
    }
    pub fn inspect(&self, name: &str, frame: usize) -> Result<String> {
        self.access()?.vm.inspect(name, frame)
    }
    pub fn disassemble(&self, name: &str) -> Result<Vec<String>> {
        self.access()?.vm.disassemble(name)
    }
    pub fn result(&self) -> Result<Evaluation> {
        self.access()?
            .outcome
            .clone()
            .unwrap_or_else(|| Err(Error::new(ErrorKind::State, "Interaction is not terminal")))
    }
    pub fn pump(&self, budget: u64) -> Result<FiberState> {
        if budget == 0 {
            return Err(Error::new(ErrorKind::Range, "Slice must be positive"));
        }
        let mut state = self.access()?;
        if state.state.is_terminal() {
            return Ok(state.state);
        }
        state.state = FiberState::Running;
        match state.vm.run_slice(budget) {
            Ok(RunState::Yielded) => state.state = FiberState::Ready,
            Ok(RunState::Waiting { .. }) => state.state = FiberState::Waiting,
            Ok(RunState::Complete(result)) => {
                state.state = FiberState::Succeeded;
                state.outcome = Some(Ok(result));
            }
            Err(error) => return Err(state.fail(error)),
        }
        Ok(state.state)
    }
    pub fn evaluate(&self, name: &str, source: &str) -> Result<Evaluation> {
        self.start(name, source)?;
        while !self.is_terminal()? {
            if crate::ThreadInterrupt::current().is_interrupted() {
                self.cancel()?;
            }
            if self.paused()? {
                return Err(Error::new(ErrorKind::State, "Interaction is paused"));
            }
            if self.pump(4096)? == FiberState::Waiting {
                let token = self.access()?.vm.pending_operation();
                if let Some(token) = token {
                    token.wait();
                }
            }
        }
        self.result()
    }
    pub fn close(&self) -> Result<()> {
        crate::native::check_entry()?;
        let mut state = self
            .execution
            .try_borrow_mut()
            .map_err(|_| Error::new(ErrorKind::State, "Cannot close running interaction"))?;
        if state.closed {
            return Ok(());
        }
        state.close()
    }
}
impl Drop for Interaction {
    fn drop(&mut self) {
        let _ = self.close();
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.close();
    }
}
