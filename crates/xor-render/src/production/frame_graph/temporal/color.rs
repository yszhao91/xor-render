//! 不可变颜色输入/候选目录；晚提交Prelude的来源不在编码时伪造。
pub(in crate::production::frame_graph) mod access;
mod api;
#[cfg(test)]
mod tests;
mod validation;

use super::TemporalGraphBuffer;
use crate::production::frame_graph::AuxiliaryGraphTexture;

/// 原target账本的真实颜色Texture格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemporalColorGraphFormat {
    Rgba16Float,
    R32Float,
    R32Uint,
    /// 旧透明/工具颜色的不可累计标记，单mip单层。
    R8Unorm,
}
impl TemporalColorGraphFormat {
    /// 单mip单层逻辑容量；不是驱动显存测量。
    pub const fn bytes_per_pixel(self) -> u64 {
        match self {
            Self::Rgba16Float => 8,
            Self::R8Unorm => 1,
            _ => 4,
        }
    }
}
/// 同一已准入owner的真实身份与完整容量。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemporalColorGraphTexture {
    pub allocation_id: u64,
    pub logical_bytes: u64,
    pub extent: [u32; 2],
    pub format: TemporalColorGraphFormat,
}
/// 当帧主附件目录；与原HdrForward、Reactive和TAA共享同一资源身份。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemporalColorGraphSources {
    pub extent: [u32; 2],
    pub sample_count: u32,
    pub hdr: AuxiliaryGraphTexture,
    pub main_depth: AuxiliaryGraphTexture,
    pub reactive_source: Option<AuxiliaryGraphTexture>,
    pub reactive: AuxiliaryGraphTexture,
}
/// 固定color/depth/id/reactive四Texture和实际256B逐view参数；无TAA用Default。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TemporalColorGraphLayout {
    pub(crate) clouds: bool,
    /// 由同一颜色准入分配的上一帧私有输入及本帧光程候选。
    pub(crate) transport: Option<[TemporalColorGraphTexture; 2]>,
    active_view_mask: u32,
    input: Option<[TemporalColorGraphTexture; 4]>,
    candidate: Option<[TemporalColorGraphTexture; 4]>,
    uniform: Option<TemporalGraphBuffer>,
}
