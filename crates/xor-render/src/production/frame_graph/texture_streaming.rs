//! 自动流送的真实候选Copy目录；未完成纹理不是Main采样来源。
mod access;
pub(in crate::production::frame_graph) use access::extend as extend_for_occlusion_query;
mod api;
use super::{MaterialGraphTexture, MaterialGraphTextureFormat, ProductionGraphError};
use std::{collections::HashSet, sync::Arc};

/// 同一次预付分配的完整Texture descriptor，Copy足迹保守覆盖全部子资源。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureStreamingGraphTexture {
    pub allocation_id: u64,
    pub logical_bytes: u64,
    pub extent: [u32; 2],
    pub mip_count: u32,
    pub format: MaterialGraphTextureFormat,
}

/// 这里只含本帧真实Copy目标；空目录不新增Upload Pass或Main读取。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextureStreamingGraphLayout {
    writes: Arc<[TextureStreamingGraphTexture]>,
}
impl TextureStreamingGraphLayout {
    pub fn new(writes: Vec<TextureStreamingGraphTexture>) -> Result<Self, ProductionGraphError> {
        let mut ids = HashSet::new();
        for t in &writes {
            let descriptor = MaterialGraphTexture {
                key: String::new(),
                source_revision: 0,
                first_source_mip: 0,
                extent: t.extent,
                mip_count: t.mip_count,
                format: t.format,
                derived_payload_digest: None,
            };
            let max_mips = 32 - t.extent[0].max(t.extent[1]).leading_zeros();
            if t.allocation_id == 0
                || !ids.insert(t.allocation_id)
                || t.extent.contains(&0)
                || t.mip_count == 0
                || t.mip_count > max_mips
                || descriptor.logical_bytes() != Some(t.logical_bytes)
            {
                return Err(ProductionGraphError::InvalidGraph(
                    "流送Copy目标分配/完整mip容量与实际descriptor不一致".into(),
                ));
            }
        }
        Ok(Self {
            writes: writes.into(),
        })
    }
    pub fn writes(&self) -> &[TextureStreamingGraphTexture] {
        &self.writes
    }
}
