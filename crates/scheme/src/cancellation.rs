use crate::{Error, ErrorKind, Result};
use alloc::sync::Arc;
use core::sync::atomic::{AtomicBool, Ordering};

/// 跨线程只发布取消信号，Scheme 派发和资源回收仍由 VM 所有者执行。
#[derive(Clone, Debug, Default)]
pub struct Cancellation(Arc<AtomicBool>);
impl Cancellation {
    /// 供平台信号处理器仅发布原子取消请求，禁止运行中清除此标志。
    pub fn shared_flag(&self) -> Arc<AtomicBool> {
        self.0.clone()
    }
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
    pub(crate) fn check(&self) -> Result<()> {
        if self.is_cancelled() {
            Err(Error::new(ErrorKind::Cancelled, "Evaluation cancelled"))
        } else {
            Ok(())
        }
    }
}
