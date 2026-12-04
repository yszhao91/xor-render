//! 计算、导入和构建均可使用的任务观察与结果契约。

/// 操作阶段不等于最终状态；提交的业务含义由宿主定义。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskPhase {
    Queued,
    Preparing,
    Running(String),
    Committing,
    Finished,
}

impl TaskPhase {
    pub fn label(&self) -> &str {
        match self {
            Self::Queued => "排队",
            Self::Preparing => "准备",
            Self::Running(label) => label,
            Self::Committing => "提交结果",
            Self::Finished => "完成",
        }
    }
}

/// 真实执行生命周期；请求取消与执行结束分开记录。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskState {
    Queued,
    Running,
    Cancelling,
    Completed,
    Failed,
    Cancelled,
}

impl TaskState {
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }
}

/// 只读观察快照；任务标识由宿主提供，不在公共库规定产品命名。
#[derive(Debug, Clone, PartialEq)]
pub struct TaskSnapshot<I> {
    pub id: I,
    pub label: String,
    pub phase: TaskPhase,
    pub progress: f32,
    pub state: TaskState,
    pub message: String,
}

/// 结果数据与失败、取消显式区分，不用空结果冒充成功。
#[derive(Debug, PartialEq, Eq)]
pub enum TaskOutcome<T> {
    Completed(T),
    Failed(String),
    Cancelled,
}

/// 执行宿主采用的类型化失败；取消不能降级成普通错误文本。
#[derive(Debug, PartialEq, Eq)]
pub enum TaskError {
    Failed(String),
    Cancelled,
}
