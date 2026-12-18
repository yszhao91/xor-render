//! TAA late参数按真实256B布局准入；旧rect/VP只能由真正submitted在prepare填入。
use bytemuck::{Pod, Zeroable};

pub(super) const UNIFORM_BYTES: u64 = std::mem::size_of::<TemporalColorUniform>() as u64;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct TemporalColorUniform {
    pub previous_raster_view_projection: [[f32; 4]; 4],
    pub current_inverse_raster_view_projection: [[f32; 4]; 4],
    pub current_rect: [f32; 4],
    pub previous_rect: [f32; 4],
    pub current_host: [f32; 4],
    pub previous_host: [f32; 4],
    pub previous_depth_params: [f32; 4],
    /// history有效、旧logicalView slot、当前slot、天空模式（0拒绝、1无限远、2云层）。模式2用两组host传递眼点/云中高与相位差，单位m。
    pub flags: [u32; 4],
    pub jitter: [f32; 4],
    /// 当前内部固定配方，不是额外作者Config或第二质量策略。
    pub response: [f32; 4],
}
impl TemporalColorUniform {
    pub(super) fn invalid(view: &super::super::view_key::TemporalView, extent: [u32; 2]) -> Self {
        Self {
            previous_raster_view_projection: [[0.0; 4]; 4],
            current_inverse_raster_view_projection: view.inverse_vp,
            current_rect: view.rect.map(|value| value as f32),
            previous_rect: [0.0; 4],
            current_host: host(extent),
            previous_host: [0.0; 4],
            previous_depth_params: [0.0; 4],
            flags: [0, 0, view.slot, 0],
            jitter: [view.jitter[0], view.jitter[1], 0.0, 0.0],
            // 混排的非时序视图权重恒为零，首帧时序视图仍需计算当前间接光。
            response: [if view.taa { 0.9 } else { 0.0 }, 1.5, 0.01, 32.0],
        }
    }
}
pub(super) fn host(extent: [u32; 2]) -> [f32; 4] {
    [
        extent[0] as f32,
        extent[1] as f32,
        1.0 / extent[0] as f32,
        1.0 / extent[1] as f32,
    ]
}
