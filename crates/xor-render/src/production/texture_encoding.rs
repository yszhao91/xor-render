//! 显式纹理编码选择与真实准入回执；不表示自动平台转码或呈现完成。
use super::MaterialGraphTextureFormat;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// 与作者 mip 驻留质量独立的编码策略；四个固定回退纹理保持 RGBA8。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaterialTextureEncodingPolicy {
    /// 默认保留原作者 RGBA8，不在热路径进行有损编码。
    #[default]
    Rgba8,
    /// 已 Cook、实际设备授权且选中尾合法时使用 BC7，否则保留同一 RGBA8 尾。
    PreferBc7,
    /// 每个合法具名资产都必须满足 BC7 前提；失败拒绝整次准入并保留旧版本。
    RequireBc7,
}

/// PreferBc7 的实际回退原因；损坏的派生资产必须报错，不记录为成功回退。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum TextureEncodingFallbackReason {
    DeviceBcUnavailable,
    CookedBc7Missing,
    UnalignedTailBase,
}

/// 当前或未来已计划的纹理格式选择；这里只保存元数据，不持有 GPU 分配。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TextureEncodingDecision {
    pub key: String,
    pub actual_format: MaterialGraphTextureFormat,
    pub fallback: Option<TextureEncodingFallbackReason>,
}

/// 来自原联合事务的状态；accepted 只表示资源编码准入，未承诺提交或显示完成。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialTextureEncodingStatus {
    pub requested: MaterialTextureEncodingPolicy,
    pub accepted: MaterialTextureEncodingPolicy,
    pub pending: bool,
    pub last_error: Option<String>,
    pub decisions: Arc<[TextureEncodingDecision]>,
}
