use crate::{Datum, Error, ErrorKind, Result, Root};
use alloc::{boxed::Box, sync::Arc, vec::Vec};
use core::time::Duration;
use std::sync::{Condvar, Mutex, MutexGuard};

/// 单调时钟的纳秒计数允许 u64 回绕；同一操作只能使用同一个时钟。
pub trait Clock: Send + Sync {
    fn now(&self) -> u64;
}
pub(crate) struct SystemClock(std::time::Instant);
impl Default for SystemClock {
    fn default() -> Self {
        Self(std::time::Instant::now())
    }
}
impl Clock for SystemClock {
    fn now(&self) -> u64 {
        self.0.elapsed().as_nanos() as u64
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PendingState {
    Pending,
    Succeeded,
    Failed,
    TimedOut,
    Cancelled,
    Abandoned,
}

pub enum HostOutcome {
    Done(Vec<Root>),
    Pending(PendingToken),
}

/// 清理 panic 的原始载荷仅向宿主开放，Scheme 无法捕获或检查它。
pub struct FatalPanic(Mutex<Box<dyn core::any::Any + Send>>);
impl core::fmt::Debug for FatalPanic {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("FatalPanic { .. }")
    }
}
impl core::fmt::Display for FatalPanic {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Native cleanup panicked")
    }
}
impl core::error::Error for FatalPanic {}
impl FatalPanic {
    pub fn with_payload<T: 'static, R>(&self, inspect: impl FnOnce(Option<&T>) -> R) -> R {
        let payload = self.0.lock().unwrap_or_else(|p| p.into_inner());
        inspect(payload.downcast_ref::<T>())
    }
}
pub(crate) fn fatal_panic(payload: Box<dyn core::any::Any + Send>) -> Error {
    let mut error = Error::new(ErrorKind::Fatal, "Native operation panicked");
    error.cause = Some(Arc::new(FatalPanic(Mutex::new(payload))));
    error
}

pub(crate) enum Completion {
    Data(Vec<Datum>),
    Values(Vec<Root>),
}
type Hook = Box<dyn FnOnce() -> Result<()> + Send>;
struct State {
    state: PendingState,
    completion: Option<Result<Completion>>,
    retired: bool,
    rejected: u64,
    cancel: Option<Hook>,
    close: Option<Hook>,
}
struct Shared {
    state: Mutex<State>,
    wake: Condvar,
    clock: Arc<dyn Clock>,
    started: u64,
    duration: u64,
    operation: u64,
    identity: Identity,
}
#[derive(Clone, Default)]
pub(crate) struct Identity {
    pub engine: Arc<()>,
    pub fiber: Arc<()>,
    pub generation: Arc<()>,
}
/// 回调线程只发布一次完成消息。取消/关闭钩子始终由 VM 所在线程执行。
#[derive(Clone)]
pub struct PendingToken(Arc<Shared>);
impl core::fmt::Debug for PendingToken {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PendingToken")
            .field("operation", &self.operation_id())
            .field("state", &self.state())
            .finish()
    }
}
impl PendingToken {
    pub(crate) fn new(
        duration: Duration,
        clock: Arc<dyn Clock>,
        operation: u64,
        identity: Identity,
        cancel: impl FnOnce() -> Result<()> + Send + 'static,
        close: impl FnOnce() -> Result<()> + Send + 'static,
    ) -> Result<Self> {
        let duration = u64::try_from(duration.as_nanos())
            .ok()
            .filter(|n| *n <= i64::MAX as u64 / 4)
            .ok_or_else(|| {
                Error::new(
                    ErrorKind::Host,
                    "Pending duration exceeds monotonic clock range",
                )
            })?;
        let started = clock.now();
        Ok(Self(Arc::new(Shared {
            state: Mutex::new(State {
                state: PendingState::Pending,
                completion: None,
                retired: false,
                rejected: 0,
                cancel: Some(Box::new(cancel)),
                close: Some(Box::new(close)),
            }),
            wake: Condvar::new(),
            clock,
            started,
            duration,
            operation,
            identity,
        })))
    }
    fn lock(&self) -> MutexGuard<'_, State> {
        self.0
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }
    pub fn operation_id(&self) -> u64 {
        self.0.operation
    }
    pub fn same_engine(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0.identity.engine, &other.0.identity.engine)
    }
    pub fn same_fiber(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0.identity.fiber, &other.0.identity.fiber)
    }
    pub fn same_generation(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0.identity.generation, &other.0.identity.generation)
    }
    pub fn state(&self) -> PendingState {
        self.lock().state
    }
    pub fn is_retired(&self) -> bool {
        self.lock().retired
    }
    pub fn rejected_completions(&self) -> u64 {
        self.lock().rejected
    }
    pub fn remaining(&self) -> Duration {
        Duration::from_nanos(
            self.0
                .duration
                .saturating_sub(self.0.clock.now().wrapping_sub(self.0.started)),
        )
    }
    fn expire(&self, state: &mut State) {
        if state.state == PendingState::Pending && self.remaining().is_zero() {
            state.state = PendingState::TimedOut;
            state.completion = Some(Err(Error::new(
                ErrorKind::HostTimeout,
                "Native operation timed out",
            )));
            self.0.wake.notify_all();
        }
    }
    pub(crate) fn ready(&self) -> bool {
        let mut state = self.lock();
        self.expire(&mut state);
        state.state != PendingState::Pending
    }
    fn publish(&self, result: Result<Completion>) -> bool {
        let mut state = self.lock();
        self.expire(&mut state);
        if state.retired || state.state != PendingState::Pending {
            state.rejected = state.rejected.saturating_add(1);
            return false;
        }
        state.state = if result.is_ok() {
            PendingState::Succeeded
        } else {
            PendingState::Failed
        };
        state.completion = Some(result);
        self.0.wake.notify_all();
        true
    }
    /// 拥有所有权的 datum 可从设备驱动/网络回调线程发布，无需进入 VM。
    pub fn succeed(&self, values: Vec<Datum>) -> Result<bool> {
        Self::check_count(values.len())?;
        Ok(self.publish(Ok(Completion::Data(values))))
    }
    /// 保留对象身份；所属 VM 会在恢复时验证所有句柄。
    pub fn succeed_values(&self, values: Vec<Root>) -> Result<bool> {
        Self::check_count(values.len())?;
        Ok(self.publish(Ok(Completion::Values(values))))
    }
    fn check_count(count: usize) -> Result<()> {
        if count > 4096 {
            Err(Error::new(
                ErrorKind::Range,
                "Pending result count exceeds 4096",
            ))
        } else {
            Ok(())
        }
    }
    pub fn fail(&self, failure: Error) -> bool {
        self.publish(Err(failure))
    }
    pub(crate) fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    pub(crate) fn wait(&self) {
        let mut state = self.lock();
        self.expire(&mut state);
        if state.state == PendingState::Pending {
            // 定期返回以检查外部 Cancellation；等待线程不运行 Scheme 或清理钩子。
            let duration = self.remaining().min(Duration::from_millis(10));
            drop(
                self.0
                    .wake
                    .wait_timeout(state, duration)
                    .unwrap_or_else(|p| p.into_inner()),
            );
        }
    }
    pub(crate) fn retire(
        &self,
        reason: Option<PendingState>,
    ) -> (Option<Result<Completion>>, Vec<Error>) {
        let (result, cancel, close) = {
            let mut state = self.lock();
            if state.retired {
                return (None, Vec::new());
            }
            self.expire(&mut state);
            if state.state == PendingState::Pending {
                state.state = reason.unwrap_or(PendingState::Abandoned);
            }
            state.retired = true;
            let cancelled = matches!(
                state.state,
                PendingState::Cancelled | PendingState::TimedOut | PendingState::Abandoned
            );
            let cancel = if cancelled {
                state.cancel.take()
            } else {
                state.cancel = None;
                None
            };
            (state.completion.take(), cancel, state.close.take())
        };
        self.0.wake.notify_all();
        let mut failures = Vec::new();
        for hook in [cancel, close].into_iter().flatten() {
            let result = (|| {
                let _boundary = crate::native::Boundary::enter()?;
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(hook))
                    .unwrap_or_else(|payload| Err(fatal_panic(payload)))
            })();
            if let Err(error) = result {
                failures.push(error);
            }
        }
        (result, failures)
    }
}

impl crate::Vm {
    pub fn set_clock(&mut self, clock: Arc<dyn Clock>) -> Result<()> {
        if self.is_running() {
            return Err(Error::new(
                ErrorKind::State,
                "Cannot change a running VM clock",
            ));
        }
        self.clock = clock;
        Ok(())
    }
    pub fn pending_operation(&self) -> Option<PendingToken> {
        self.host_wait.clone()
    }
    pub fn cleanup_failures(&self) -> &[Error] {
        &self.cleanup_failures
    }
    pub(crate) fn wait_for_host(&self) {
        if let Some(token) = &self.host_wait {
            token.wait();
        }
    }
    pub(crate) fn retire_operation(
        &mut self,
        token: &PendingToken,
        reason: Option<PendingState>,
    ) -> (Option<Result<Completion>>, Option<Error>) {
        let (completion, failures) = token.retire(reason);
        self.cleanup_failures.extend(
            failures
                .iter()
                .take(64usize.saturating_sub(self.cleanup_failures.len()))
                .cloned(),
        );
        if failures.is_empty() {
            return (completion, None);
        }
        let mut failures = failures;
        let mut error =
            if let Some(index) = failures.iter().position(|e| e.kind == ErrorKind::Fatal) {
                failures.remove(index)
            } else {
                Error::new(ErrorKind::Host, "Pending operation resource cleanup failed")
            };
        error.suppressed.extend(failures);
        (completion, Some(error))
    }
    pub(crate) fn abandon_operation(
        &mut self,
        token: PendingToken,
        reason: PendingState,
        mut error: Error,
    ) -> Error {
        let (_, cleanup) = self.retire_operation(&token, Some(reason));
        if let Some(mut cleanup) = cleanup {
            if cleanup.kind == ErrorKind::Fatal {
                cleanup.suppressed.push(error);
                return cleanup;
            }
            error.suppressed.push(cleanup);
        }
        error
    }
    pub(crate) fn resume_host(&mut self) -> Result<Vec<crate::heap::Value>> {
        let token = self
            .host_wait
            .take()
            .ok_or_else(|| Error::new(ErrorKind::State, "Missing host operation"))?;
        let (completion, cleanup) = self.retire_operation(&token, None);
        if let Some(cleanup) = cleanup {
            return Err(cleanup);
        }
        match completion
            .ok_or_else(|| Error::new(ErrorKind::State, "Host operation was not ready"))??
        {
            Completion::Data(values) => values
                .iter()
                .map(|value| self.import(value, true, 0))
                .collect(),
            Completion::Values(values) => values
                .iter()
                .map(|value| {
                    self.roots
                        .get(value)
                        .map_err(|_| Error::new(ErrorKind::Host, "Foreign pending result"))
                })
                .collect(),
        }
    }
    /// 主动释放当前执行拥有的资源；可以再次 start。Drop 也执行相同清理。
    pub fn abort(&mut self) -> Result<()> {
        if !self.is_running() {
            return Ok(());
        }
        self.cancel();
        match self.run_slice(1) {
            Err(error) if error.kind == ErrorKind::Cancelled && error.suppressed.is_empty() => {
                Ok(())
            }
            Err(error) => Err(error),
            _ => Err(Error::new(
                ErrorKind::State,
                "Cancelled execution did not terminate",
            )),
        }
    }
}

impl Drop for crate::Vm {
    fn drop(&mut self) {
        if let Some(token) = self.host_wait.take() {
            self.retire_operation(&token, Some(PendingState::Cancelled));
        }
        self.files.close();
        self.expansion.close_files();
    }
}
