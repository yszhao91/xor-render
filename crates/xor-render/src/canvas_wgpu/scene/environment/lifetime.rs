//! Ready仅由真实提交完成回调发布；取消析构不发布成功。
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Debug, Default)]
pub(super) struct CookCompletionToken(Arc<AtomicBool>);

impl CookCompletionToken {
    pub(super) fn is_ready(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    pub(super) fn completed(&self) {
        self.0.store(true, Ordering::Release);
    }
}
