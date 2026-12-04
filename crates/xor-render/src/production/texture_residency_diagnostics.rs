//! 纹理质量请求、实际准入版本和采样资源费用；不代表GPU呈现回执。
use super::MaterialTextureResidencyPolicy;
use serde::{Deserialize, Serialize};

/// 宿主实时查询；请求排队或恢复等待时不能展示为已应用画质。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MaterialTextureResidencyStatus {
    pub requested: MaterialTextureResidencyPolicy,
    /// 最近完整联合准入通过的编码资源版本；可能尚未提交到GPU。
    pub accepted: MaterialTextureResidencyPolicy,
    pub pending: bool,
    /// 待处理请求最近一次真实帧错误；成功重试或新请求会清除。
    pub last_error: Option<String>,
}

/// 最近成功编码帧的数据；冷采样Uniform初始化独立于原材质64B参数。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MaterialTextureResidencyDiagnostics {
    pub requested: MaterialTextureResidencyPolicy,
    pub accepted: MaterialTextureResidencyPolicy,
    pub pending: bool,
    /// 当前唯一实际48B采样Uniform，已计入原scene_table账本。
    pub sampling_uniform_capacity_bytes: u64,
    /// 本帧实际映射初始化字节；不计入encoder暂存Copy或热重放。
    pub uploaded_sampling_uniform_bytes: u64,
}

/// 最近成功编码的候选流送事实；实际GPU完成和App画质验收独立报告。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MaterialTextureStreamingDiagnostics {
    pub recorded: bool,
    pub queued_sources: u32,
    pub pending_candidates: u32,
    pub ready_candidates: u32,
    pub candidate_bytes: u64,
    /// 仅候选的256B对齐Copy；原fallback初始化仍计完整frame_upload_bytes。
    pub new_padded_copy_bytes: u64,
    pub replayed_copy_bytes: u64,
    pub soft_selected_bytes: u64,
    pub soft_budget_unsatisfied: bool,
    pub hard_budget_blocked: bool,
    pub upload_budget_blocked: bool,
    pub conservative_full_sources: u32,
}
