//! 被动任务状态记录，不持有工作线程或应用对象。

use super::{TaskId, TaskProgress, TaskStatus};

/// 后台操作的可观察记录；执行与取消确认由真正的执行宿主负责。
pub struct BackgroundTask {
    id: TaskId,
    name: String,
    status: TaskStatus,
    progress: Option<TaskProgress>,
    error_message: Option<String>,
}

impl BackgroundTask {
    pub fn new(id: TaskId, name: String) -> Self {
        Self {
            id,
            name,
            status: TaskStatus::Pending,
            progress: None,
            error_message: None,
        }
    }

    pub fn id(&self) -> TaskId {
        self.id
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn status(&self) -> TaskStatus {
        self.status
    }
    pub fn progress(&self) -> Option<&TaskProgress> {
        self.progress.as_ref()
    }
    pub fn error_message(&self) -> Option<&str> {
        self.error_message.as_deref()
    }
    pub fn start(&mut self) {
        self.status = TaskStatus::Running;
    }
    pub fn update_progress(&mut self, progress: TaskProgress) {
        self.progress = Some(progress);
    }
    pub fn complete(&mut self) {
        self.status = TaskStatus::Completed;
    }

    pub fn fail(&mut self, error: String) {
        self.status = TaskStatus::Failed;
        self.error_message = Some(error);
    }

    pub fn cancel(&mut self) {
        self.status = TaskStatus::Cancelled;
    }

    pub fn is_finished(&self) -> bool {
        matches!(
            self.status,
            TaskStatus::Completed | TaskStatus::Failed | TaskStatus::Cancelled
        )
    }
}
