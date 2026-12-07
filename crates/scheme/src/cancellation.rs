use crate::{Error, ErrorKind, Result};
use alloc::sync::Arc;
use core::sync::atomic::{AtomicBool, Ordering};

/// 跨线程只发布取消信号，Scheme 派发和资源回收仍由 VM 所有者执行。
#[derive(Clone, Debug, Default)]
pub struct Cancellation {
    flag: Arc<AtomicBool>,
    #[cfg(feature = "std")]
    listeners: Arc<crate::wake::Listeners>,
    #[cfg(feature = "std")]
    raw_flag_exposed: Arc<AtomicBool>,
    #[cfg(test)]
    probe: Option<Arc<(core::sync::atomic::AtomicUsize, usize)>>,
}
impl Cancellation {
    pub(crate) fn reset_owned(&self) {
        self.flag.store(false, Ordering::Release);
    }
    /// 供平台信号处理器仅发布原子取消请求，禁止运行中清除此标志。
    pub fn shared_flag(&self) -> Arc<AtomicBool> {
        #[cfg(feature = "std")]
        {
            self.raw_flag_exposed.store(true, Ordering::Release);
            self.listeners.notify();
        }
        self.flag.clone()
    }
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::Release);
        #[cfg(feature = "std")]
        self.listeners.notify();
    }
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::Acquire)
    }
    #[cfg(feature = "std")]
    pub(crate) fn subscribe(&self, signal: &Arc<crate::wake::Signal>) {
        self.listeners.subscribe(signal);
    }
    #[cfg(feature = "std")]
    pub(crate) fn needs_poll(&self) -> bool {
        self.raw_flag_exposed.load(Ordering::Acquire)
    }
    pub(crate) fn check(&self) -> Result<()> {
        #[cfg(test)]
        if !self.is_cancelled()
            && self
                .probe
                .as_ref()
                .is_some_and(|probe| probe.0.fetch_add(1, Ordering::SeqCst) + 1 >= probe.1)
        {
            self.cancel();
        }
        if self.is_cancelled() {
            Err(Error::try_message(
                ErrorKind::Cancelled,
                "Evaluation cancelled",
            ))
        } else {
            Ok(())
        }
    }
    #[cfg(test)]
    pub(crate) fn after_polls(
        count: usize,
    ) -> (Self, Arc<(core::sync::atomic::AtomicUsize, usize)>) {
        let probe = Arc::new((core::sync::atomic::AtomicUsize::new(0), count));
        (
            Self {
                probe: Some(probe.clone()),
                ..Self::default()
            },
            probe,
        )
    }
}
