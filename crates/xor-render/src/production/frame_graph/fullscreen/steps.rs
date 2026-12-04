//! 作者全屏任务的局部键；通用ProductionPass只保无payload的历史身份。
use super::P;
// 默认CPU合同仅持有空布局的步骤类型；步骤值由GPU后端或合同测试构造。
#[cfg_attr(
    not(any(test, feature = "wgpu-backend")),
    allow(
        dead_code,
        reason = "CPU合同保留空布局的步骤类型，值由后端或合同测试构造"
    )
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FullscreenGraphStep {
    Upload,
    Draw(u8),
    Readback,
}
#[cfg_attr(
    not(any(test, feature = "wgpu-backend")),
    allow(dead_code, reason = "步骤映射保留同一正文供后端与CPU测试消费")
)]
impl FullscreenGraphStep {
    pub(crate) fn production_pass(self) -> P {
        match self {
            Self::Upload => P::AuthorComputeUpload,
            Self::Draw(_) => P::AuthorFullscreen,
            Self::Readback => P::AuthorComputeReadback,
        }
    }
}
