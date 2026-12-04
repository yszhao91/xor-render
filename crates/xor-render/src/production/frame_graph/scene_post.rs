//! 单HDR作者pass的真实候选目录；TAA捕获源仍在插点之前固定。
mod access;
#[cfg(feature = "wgpu-backend")]
mod api;
#[cfg(all(test, feature = "wgpu-backend"))]
mod tests;
use super::ProductionGraphError;
use super::{TemporalColorGraphFormat, TemporalColorGraphTexture, TemporalGraphBuffer};
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ScenePostGraphLayout {
    output: Option<TemporalColorGraphTexture>,
    uniform: Option<TemporalGraphBuffer>,
    active_view_mask: u32,
}
impl ScenePostGraphLayout {
    #[cfg_attr(
        not(feature = "wgpu-backend"),
        allow(
            dead_code,
            reason = "保留无设备参数校验，生产消费者及相应测试在GPU后端"
        )
    )]
    pub(crate) fn new(
        mask: u32,
        output: TemporalColorGraphTexture,
        uniform: Option<TemporalGraphBuffer>,
    ) -> Result<Self, ProductionGraphError> {
        if mask == 0
            || mask & !0xffff != 0
            || output.allocation_id == 0
            || output.extent.contains(&0)
            || output.format != TemporalColorGraphFormat::Rgba16Float
            || u64::from(output.extent[0])
                .checked_mul(u64::from(output.extent[1]))
                .and_then(|n| n.checked_mul(8))
                != Some(output.logical_bytes)
            || uniform.is_some_and(|u| {
                u.allocation_id == 0
                    || u.logical_bytes < xor_asset::SCENE_POST_VIEW_BYTES
                    || u.usage != super::TemporalGraphBufferUsage::Uniform
            })
        {
            return Err(ProductionGraphError::InvalidGraph(
                "ScenePost真实view/附件/Uniform目录无效".into(),
            ));
        }
        Ok(Self {
            output: Some(output),
            uniform,
            active_view_mask: mask,
        })
    }
    pub(crate) fn enabled(&self) -> bool {
        self.output.is_some()
    }
    pub(crate) fn output(&self) -> Option<TemporalColorGraphTexture> {
        self.output
    }
}
pub(in crate::production::frame_graph) use access::attach;
