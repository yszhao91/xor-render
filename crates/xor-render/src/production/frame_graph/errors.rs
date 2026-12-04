//! 保持既有公开错误类型和消息，实际图编译拒绝不会创建GPU资源。
use crate::PassId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProductionGraphError {
    InvalidGraph(String),
    UnknownPass(PassId),
}

impl std::fmt::Display for ProductionGraphError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidGraph(error) => write!(formatter, "生产帧图编译失败：{error}"),
            Self::UnknownPass(pass) => write!(formatter, "生产帧图包含未知 Pass：{}", pass.0),
        }
    }
}

impl std::error::Error for ProductionGraphError {}
