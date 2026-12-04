//! 被动任务记录的标识与进度；保持既有编辑器公共接口的值语义。

/// 管理器内的任务标识，不代表文档、实体或渲染资源。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TaskId(u64);

impl TaskId {
    pub fn new(id: u64) -> Self {
        Self(id)
    }
}

/// 被动任务记录的状态；取消记录不等于执行线程已经退出。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

/// 可用于导入、构建、计算等不同领域的计数进度。
#[derive(Debug, Clone)]
pub struct TaskProgress {
    current: u64,
    total: u64,
    message: String,
}

impl TaskProgress {
    pub fn new(current: u64, total: u64, message: String) -> Self {
        Self {
            current,
            total,
            message,
        }
    }

    pub fn current(&self) -> u64 {
        self.current
    }

    pub fn total(&self) -> u64 {
        self.total
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn percentage(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            (self.current as f32 / self.total as f32) * 100.0
        }
    }
}
