//! 协作取消能力，不携带任何 UI 或文档语义。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// 克隆共享同一取消请求；执行器必须在安全检查点确认退出。
#[derive(Debug, Clone, Default)]
pub struct TaskCancellation {
    requested: Arc<AtomicBool>,
}

impl TaskCancellation {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn is_requested(&self) -> bool {
        self.requested.load(Ordering::Acquire)
    }
    pub fn request(&self) {
        self.requested.store(true, Ordering::Release);
    }
}
