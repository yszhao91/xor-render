//! 共享表面与真实附件池的编码事实；不把逻辑费用当物理VRAM或GPU完成。
use crate::canvas::CanvasAuxiliaryOutputs;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FrameAttachmentPoolDiagnostics {
    pub recorded: bool,
    /// 池内含当前/忙碌/空闲owner；不会重复计入全存活预算。
    pub cached_textures: u32,
    pub idle_textures: u32,
    pub cached_bytes: u64,
    pub idle_bytes: u64,
    /// 实际commit累计，不计仅尝试/取消的计划。
    pub created_textures: u64,
    pub reused_textures: u64,
    pub evicted_textures: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SharedSurfaceDiagnostics {
    pub recorded: bool,
    pub produced_view_count: u32,
    pub requested: CanvasAuxiliaryOutputs,
    /// source depth/normal/ID与resolved实际Texture容量；已包含在target总账。
    pub texture_capacity_bytes: u64,
    /// ID请求才存在的源对象token Buffer；与旧版本共用target总账。
    pub identity_capacity_bytes: u64,
    /// CPU目录条数，不表示实际可见对象或GPU fragment数量。
    pub source_object_count: u32,
}
