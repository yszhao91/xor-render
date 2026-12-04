//! 纯作者准入错误；不包含GPU候选或可变恢复状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanvasReflectionProbeError {
    /// 目录验证时标明原作者项；独立项验证为None。
    pub index: Option<usize>,
    pub reason: &'static str,
}

impl CanvasReflectionProbeError {
    pub(super) const fn new(reason: &'static str) -> Self {
        Self {
            index: None,
            reason,
        }
    }
}

impl std::fmt::Display for CanvasReflectionProbeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(index) = self.index {
            write!(formatter, "反射探针第{index}项：{}", self.reason)
        } else {
            write!(formatter, "反射探针：{}", self.reason)
        }
    }
}

impl std::error::Error for CanvasReflectionProbeError {}
