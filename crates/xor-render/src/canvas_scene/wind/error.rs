//! 参数错误只描述作者字段，不隐含设备或资源准入已经通过。

/// 内建风配方的严格参数错误。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasWindError {
    /// 有限域、符号或方向资格不符合配方。
    InvalidParameter { field: &'static str },
}

impl std::fmt::Display for CanvasWindError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidParameter { field } => write!(formatter, "风动参数{field}无效"),
        }
    }
}

impl std::error::Error for CanvasWindError {}
