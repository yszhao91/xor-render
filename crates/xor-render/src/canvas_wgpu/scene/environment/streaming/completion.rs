//! 每次Compute尝试只由自己的真实callback完成；命令析构不会假冒GPU完成。
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

/// 只用本帧已冻结事实判断完整；Copy完成不能替代recipe前缀。
pub(super) fn candidate_is_complete(
    progress: super::types::CandidateProgressSnapshot,
    rows: u32,
    recipes: usize,
    parameters_completed: bool,
) -> bool {
    progress.source_rows_completed == rows
        && progress.recipe_prefix_completed == recipes
        && parameters_completed
}

#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu::scene::environment) struct CookBatchToken(Arc<AtomicU8>);

impl Default for CookBatchToken {
    fn default() -> Self {
        Self(Arc::new(AtomicU8::new(2)))
    }
}

impl CookBatchToken {
    pub(in crate::canvas_wgpu::scene::environment) fn is_completed(&self) -> bool {
        self.0.load(Ordering::Acquire) == 1
    }
    pub(in crate::canvas_wgpu::scene::environment) fn is_pending(&self) -> bool {
        self.0.load(Ordering::Acquire) == 0
    }
    pub(in crate::canvas_wgpu::scene::environment) fn begin(&self) -> CookExecutionGuard {
        assert_eq!(
            self.0.swap(0, Ordering::AcqRel),
            2,
            "同batch只允许一个Compute尝试"
        );
        CookExecutionGuard {
            token: self.clone(),
        }
    }
}

pub(in crate::canvas_wgpu::scene::environment) struct CookExecutionGuard {
    token: CookBatchToken,
}

impl CookExecutionGuard {
    pub(in crate::canvas_wgpu::scene::environment) fn completed(&self) {
        self.token.0.store(1, Ordering::Release);
    }
}

impl Drop for CookExecutionGuard {
    fn drop(&mut self) {
        let _ = self
            .token
            .0
            .compare_exchange(0, 2, Ordering::AcqRel, Ordering::Acquire);
    }
}
