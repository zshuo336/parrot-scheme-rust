use crate::{
    Cancellation, Engine, EngineConfig, Error, ErrorKind, Evaluation, Fiber, FiberState, Result,
};
use alloc::{
    boxed::Box,
    collections::VecDeque,
    string::String,
    sync::{Arc, Weak},
    vec::Vec,
};
use core::{fmt, time::Duration};
use std::sync::{Condvar, Mutex, MutexGuard};

pub type ExecutionScope = Box<dyn FnOnce(&Fiber) -> Result<()> + Send>;
pub type Enrollment = Box<dyn FnOnce(&Fiber) -> Result<ExecutionScope> + Send>;
#[derive(Clone, Debug)]
pub enum AwaitError {
    Timeout,
    Cancelled,
    Failure(Error),
    State(Error),
}
impl fmt::Display for AwaitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Timeout => f.write_str("Execution wait timed out"),
            Self::Cancelled => f.write_str("Execution cancelled before start"),
            Self::Failure(error) | Self::State(error) => error.fmt(f),
        }
    }
}
impl core::error::Error for AwaitError {}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Queued,
    Compiling,
    Running,
    Finished,
}
struct TaskState {
    stage: Stage,
    cancelled: bool,
    outcome: Option<core::result::Result<Evaluation, AwaitError>>,
}
struct Task {
    state: Mutex<TaskState>,
    done: Condvar,
    cancellation: Cancellation,
    control: Weak<Control>,
    source: String,
    budget: u64,
    arguments: Vec<String>,
    enrollment: Mutex<Option<Enrollment>>,
}
struct State {
    queue: VecDeque<Arc<Task>>,
    admitted: usize,
    closed: bool,
    terminated: bool,
    failure: Option<Error>,
    owner: Option<std::thread::ThreadId>,
    tasks: Vec<Weak<Task>>,
}
struct Control {
    state: Mutex<State>,
    work: Condvar,
    capacity: usize,
}
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poison| poison.into_inner())
}
fn bounds(duration: Duration) -> Result<()> {
    if duration.as_nanos() > (i64::MAX / 4) as u128 {
        Err(Error::new(
            ErrorKind::Range,
            "Wait exceeds monotonic clock range",
        ))
    } else {
        Ok(())
    }
}
impl Control {
    fn check_wait(&self) -> Result<()> {
        if lock(&self.state).owner == Some(std::thread::current().id()) {
            Err(Error::new(
                ErrorKind::State,
                "Executor owner cannot wait on itself",
            ))
        } else {
            Ok(())
        }
    }
    fn stop(&self, failure: Option<Error>) {
        let tasks = {
            let mut state = lock(&self.state);
            state.closed = true;
            if state.failure.is_none() {
                state.failure = failure;
            }
            state
                .tasks
                .iter()
                .filter_map(Weak::upgrade)
                .collect::<Vec<_>>()
        };
        for task in tasks {
            task.cancellation.cancel();
        }
        self.work.notify_all();
    }
}
/// 可跨线程共享的提交与取消句柄；语言派发和清理始终发生在唯一 owner 上。
#[derive(Clone)]
pub struct Execution(Arc<Task>);
impl Execution {
    pub fn is_finished(&self) -> bool {
        lock(&self.0.state).outcome.is_some()
    }
    pub fn cancel(&self) -> bool {
        let mut state = lock(&self.0.state);
        if state.outcome.is_some() || state.cancelled {
            return false;
        }
        state.cancelled = true;
        self.0.cancellation.cancel();
        if state.stage == Stage::Queued {
            state.stage = Stage::Finished;
            state.outcome = Some(Err(AwaitError::Cancelled));
            if let Some(control) = self.0.control.upgrade() {
                lock(&control.state).admitted -= 1;
                control.work.notify_all();
            }
            self.0.done.notify_all();
        } else if let Some(control) = self.0.control.upgrade() {
            control.work.notify_all();
        }
        true
    }
    pub fn wait(&self, maximum: Duration) -> core::result::Result<Evaluation, AwaitError> {
        bounds(maximum).map_err(AwaitError::State)?;
        if let Some(control) = self.0.control.upgrade() {
            control.check_wait().map_err(AwaitError::State)?;
        }
        let started = std::time::Instant::now();
        let mut state = lock(&self.0.state);
        loop {
            if let Some(outcome) = &state.outcome {
                return outcome.clone();
            }
            let remaining = maximum.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                return Err(AwaitError::Timeout);
            }
            state = self
                .0
                .done
                .wait_timeout(state, remaining)
                .unwrap_or_else(|p| p.into_inner())
                .0;
        }
    }
}

pub struct SchemeExecutor {
    control: Arc<Control>,
    worker: Mutex<Option<std::thread::JoinHandle<()>>>,
    budget: u64,
}
impl SchemeExecutor {
    pub fn new(
        config: EngineConfig,
        capacity: usize,
        parallelism: usize,
        slice: u64,
    ) -> Result<Self> {
        if capacity == 0
            || capacity > 1024
            || parallelism == 0
            || parallelism > capacity
            || parallelism > 4
            || slice == 0
        {
            return Err(Error::new(
                ErrorKind::Range,
                "Invalid executor capacity, parallelism or slice",
            ));
        }
        let control = Arc::new(Control {
            state: Mutex::new(State {
                queue: VecDeque::new(),
                admitted: 0,
                closed: false,
                terminated: false,
                failure: None,
                owner: None,
                tasks: Vec::new(),
            }),
            work: Condvar::new(),
            capacity,
        });
        let owner = control.clone();
        let budget = config.limits.instructions;
        let worker = std::thread::Builder::new()
            .name("parrot-scheme-owner".into())
            .stack_size(4 * 1024 * 1024)
            .spawn(move || dispatch(owner, config, parallelism, slice))
            .map_err(Error::host)?;
        Ok(Self {
            control,
            worker: Mutex::new(Some(worker)),
            budget,
        })
    }
    pub fn submit(&self, source: &str) -> Result<Execution> {
        self.submit_with(source, self.budget, alloc::vec!["embedded.ss".into()], None)
    }
    pub fn submit_with(
        &self,
        source: &str,
        budget: u64,
        arguments: Vec<String>,
        enrollment: Option<Enrollment>,
    ) -> Result<Execution> {
        if budget == 0 {
            return Err(Error::new(
                ErrorKind::Range,
                "Execution budget must be positive",
            ));
        }
        crate::programs::validate(&arguments)?;
        let mut state = lock(&self.control.state);
        if state.closed || state.admitted >= self.control.capacity {
            return Err(Error::new(
                ErrorKind::State,
                "Executor closed or admission capacity exhausted",
            ));
        }
        let task = Arc::new(Task {
            state: Mutex::new(TaskState {
                stage: Stage::Queued,
                cancelled: false,
                outcome: None,
            }),
            done: Condvar::new(),
            cancellation: Cancellation::default(),
            control: Arc::downgrade(&self.control),
            source: source.into(),
            budget,
            arguments,
            enrollment: Mutex::new(enrollment),
        });
        state.tasks.retain(|task| task.strong_count() > 0);
        state.tasks.push(Arc::downgrade(&task));
        state.admitted += 1;
        state.queue.push_back(task.clone());
        self.control.work.notify_all();
        Ok(Execution(task))
    }
    pub fn close(&self) {
        self.control.stop(None);
    }
    pub fn termination_failure(&self) -> Option<Error> {
        lock(&self.control.state).failure.clone()
    }
    pub fn await_termination(&self, maximum: Duration) -> Result<bool> {
        bounds(maximum)?;
        self.control.check_wait()?;
        let started = std::time::Instant::now();
        let mut state = lock(&self.control.state);
        while !state.terminated {
            let remaining = maximum.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                return Ok(false);
            }
            state = self
                .control
                .work
                .wait_timeout(state, remaining)
                .unwrap_or_else(|p| p.into_inner())
                .0;
        }
        drop(state);
        if let Some(worker) = lock(&self.worker).take() {
            worker.join().map_err(crate::pending::fatal_panic)?;
        }
        Ok(true)
    }
}
impl Drop for SchemeExecutor {
    fn drop(&mut self) {
        self.close();
    }
}

struct Active {
    task: Arc<Task>,
    fiber: Fiber,
    scope: Option<ExecutionScope>,
}
fn publish(task: &Task, outcome: core::result::Result<Evaluation, AwaitError>) {
    let mut state = lock(&task.state);
    if state.outcome.is_some() {
        return;
    }
    state.stage = Stage::Finished;
    if let Some(control) = task.control.upgrade() {
        lock(&control.state).admitted -= 1;
        control.work.notify_all();
    }
    state.outcome = Some(outcome);
    task.done.notify_all();
}
fn merge(result: Result<Evaluation>, cleanup: Error) -> Result<Evaluation> {
    match result {
        Ok(_) => Err(cleanup),
        Err(mut error) if error.kind == ErrorKind::Fatal || cleanup.kind != ErrorKind::Fatal => {
            error.suppressed.push(cleanup);
            Err(error)
        }
        Err(error) => {
            let mut cleanup = cleanup;
            cleanup.suppressed.push(error);
            Err(cleanup)
        }
    }
}
fn protected<T>(operation: impl FnOnce() -> Result<T>) -> Result<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(operation))
        .unwrap_or_else(|panic| Err(crate::pending::fatal_panic(panic)))
}
fn complete(mut active: Active, mut result: Result<Evaluation>, control: &Control) {
    if let Some(scope) = active.scope.take() {
        if let Err(error) = protected(|| scope(&active.fiber)) {
            result = merge(result, error);
        }
    }
    if let Err(error) = &result {
        if error.kind == ErrorKind::Fatal {
            control.stop(Some(error.clone()));
        }
    }
    publish(&active.task, result.map_err(AwaitError::Failure));
}
fn dispatch(control: Arc<Control>, config: EngineConfig, parallelism: usize, slice: u64) {
    lock(&control.state).owner = Some(std::thread::current().id());
    let mut engine = Engine::new(config);
    let mut active: Vec<Active> = Vec::new();
    let outcome =
        protected(|| dispatch_loop(&control, &mut engine, &mut active, parallelism, slice));
    if let Err(error) = outcome {
        control.stop(Some(error.clone()));
        for item in active.drain(..) {
            let _ = protected(|| item.fiber.close());
            let _ = protected(|| {
                complete(item, Err(error.clone()), &control);
                Ok(())
            });
        }
        let _ = protected(|| engine.close());
    }
    // 即使 owner 内部意外 panic，也必须唤醒所有已接收任务的等待者。
    let (tasks, failure) = {
        let state = lock(&control.state);
        (
            state
                .tasks
                .iter()
                .filter_map(Weak::upgrade)
                .collect::<Vec<_>>(),
            state.failure.clone(),
        )
    };
    for task in tasks {
        publish(
            &task,
            Err(failure
                .clone()
                .map_or(AwaitError::Cancelled, AwaitError::Failure)),
        );
    }
    lock(&control.state).terminated = true;
    control.work.notify_all();
}
fn dispatch_loop(
    control: &Control,
    engine: &mut Engine,
    active: &mut Vec<Active>,
    parallelism: usize,
    slice: u64,
) -> Result<()> {
    loop {
        let stopping = lock(&control.state).closed;
        if stopping {
            let queue = {
                let mut state = lock(&control.state);
                core::mem::take(&mut state.queue)
            };
            for item in active.drain(..) {
                let _ = item.fiber.close();
                let result = item.fiber.result();
                complete(item, result, control);
            }
            if let Err(error) = engine.close() {
                control.stop(Some(error));
            }
            for task in queue {
                let failure = lock(&control.state).failure.clone();
                publish(
                    &task,
                    Err(failure.map_or(AwaitError::Cancelled, AwaitError::Failure)),
                );
            }
            return Ok(());
        }
        while active.len() < parallelism && !lock(&control.state).closed {
            let task = lock(&control.state).queue.pop_front();
            let Some(task) = task else {
                break;
            };
            {
                let mut state = lock(&task.state);
                if state.outcome.is_some() {
                    continue;
                }
                state.stage = Stage::Compiling;
            }
            let fiber = match protected(|| {
                engine.start_with(
                    &task.source,
                    task.budget,
                    task.cancellation.clone(),
                    task.arguments.clone(),
                )
            }) {
                Ok(fiber) => fiber,
                Err(error) => {
                    if error.kind == ErrorKind::Fatal {
                        control.stop(Some(error.clone()));
                    }
                    publish(&task, Err(AwaitError::Failure(error)));
                    continue;
                }
            };
            let enrollment = lock(&task.enrollment).take();
            let scope = match enrollment
                .map(|enrollment| protected(|| enrollment(&fiber)))
                .transpose()
            {
                Ok(scope) => scope,
                Err(error) => {
                    let _ = fiber.close();
                    complete(
                        Active {
                            task,
                            fiber,
                            scope: None,
                        },
                        Err(error),
                        control,
                    );
                    continue;
                }
            };
            lock(&task.state).stage = Stage::Running;
            active.push(Active { task, fiber, scope });
        }
        let mut index = 0;
        let mut runnable = false;
        while index < active.len() && !lock(&control.state).closed {
            let outcome = active[index].fiber.run_slice(slice);
            match outcome {
                Ok(state) if !state.is_terminal() => {
                    runnable |= state != FiberState::Waiting;
                    index += 1;
                }
                _ => {
                    let item = active.remove(index);
                    let result = item.fiber.result();
                    complete(item, result, control);
                }
            }
        }
        if !runnable {
            let state = lock(&control.state);
            if !state.closed && (state.queue.is_empty() || active.len() >= parallelism) {
                let duration = if active.is_empty() {
                    Duration::from_secs(60)
                } else {
                    Duration::from_millis(1)
                };
                drop(
                    control
                        .work
                        .wait_timeout(state, duration)
                        .unwrap_or_else(|p| p.into_inner()),
                );
            }
        }
    }
}
