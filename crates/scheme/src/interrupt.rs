use alloc::sync::Arc;
use core::sync::atomic::{AtomicBool, Ordering};

/// Rust 标准库没有线程中断 API；宿主保留此句柄向所属线程发布协作中断。
#[derive(Clone, Default)]
pub struct ThreadInterrupt(Arc<AtomicBool>);
std::thread_local! {
    static CURRENT: ThreadInterrupt = ThreadInterrupt::default();
}
impl ThreadInterrupt {
    pub fn current() -> Self {
        CURRENT.with(Clone::clone)
    }
    pub fn interrupt(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub fn is_interrupted(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
    /// 等待事件时消费中断；阻塞求值和宿主回调取消则保留中断信号。
    pub fn take(&self) -> bool {
        self.0.swap(false, Ordering::AcqRel)
    }
}
