//! 与产品无关的任务状态、进度、结果和协作取消契约。
//!
//! `BackgroundTaskManager` 只维护状态记录，不是执行器；调度使用
//! `JobExecutor`，文档校验、结果提交和产品任务标识由宿主负责。

mod cancellation;
mod manager;
mod model;
mod record;
mod snapshot;

pub use cancellation::TaskCancellation;
pub use manager::BackgroundTaskManager;
pub use model::{TaskId, TaskProgress, TaskStatus};
pub use record::BackgroundTask;
pub use snapshot::{TaskError, TaskOutcome, TaskPhase, TaskSnapshot, TaskState};
