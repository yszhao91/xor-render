use super::super::CanvasRenderError;
use std::fmt;

/// Compute保持可诊断错误，失败不发布假完成或零输出。
#[derive(Debug)]
pub enum ComputeError {
    Invalid(String),
    Unsupported(String),
    ContextMismatch,
    Capacity {
        required_bytes: u64,
        limit_bytes: u64,
    },
    NotSubmitted,
    DeviceLost(String),
    Readback(String),
    Renderer(CanvasRenderError),
}
impl fmt::Display for ComputeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(s) => write!(f, "Compute请求无效：{s}"),
            Self::Unsupported(s) => write!(f, "Compute能力未接通：{s}"),
            Self::ContextMismatch => f.write_str("Compute来源不是同一GPU Context"),
            Self::Capacity {
                required_bytes,
                limit_bytes,
            } => write!(
                f,
                "Compute原资源预算不足：需要{required_bytes}B，上限{limit_bytes}B"
            ),
            Self::NotSubmitted => f.write_str("Compute尚未成功提交，不能读回"),
            Self::DeviceLost(s) => write!(f, "Compute设备失效：{s}"),
            Self::Readback(s) => write!(f, "Compute读回失败：{s}"),
            Self::Renderer(e) => write!(f, "Compute原Host准入失败：{e}"),
        }
    }
}
impl std::error::Error for ComputeError {}
impl From<CanvasRenderError> for ComputeError {
    fn from(e: CanvasRenderError) -> Self {
        Self::Renderer(e)
    }
}
impl From<crate::canvas_wgpu::resource_budget::ResourceBudgetError> for ComputeError {
    fn from(e: crate::canvas_wgpu::resource_budget::ResourceBudgetError) -> Self {
        use crate::canvas_wgpu::resource_budget::ResourceBudgetError;
        match e {
            ResourceBudgetError::Capacity {
                required_bytes,
                limit_bytes,
            } => Self::Capacity {
                required_bytes,
                limit_bytes,
            },
            other => Self::Invalid(format!("原资源预算算术/票据拒绝：{other:?}")),
        }
    }
}
