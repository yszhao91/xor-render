//! 任务调度入口；依赖任务与有界独立任务共用应用生命周期内的工作池。
mod detached;
mod execution;
mod job;
mod platform;
mod queue;
mod system;
mod worker;

pub use detached::{
    DetachedJobHandle, DetachedJobState, TrySubmitError, TrySubmitErrorKind, MAX_DETACHED_JOBS,
};
pub use job::{Job, JobExecutor};
pub use platform::JobSystemInitError;
pub use system::JobSystem;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
