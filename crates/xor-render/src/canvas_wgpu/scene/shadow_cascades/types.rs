//! 唯一CSM400B与整型selector16B；矩阵按GPU列布局，不序列化padding。
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(in crate::canvas_wgpu::scene) struct ShadowCsmParams {
    pub(in crate::canvas_wgpu::scene) light_view_projections: [[[f32; 4]; 4]; 4],
    pub(in crate::canvas_wgpu::scene) split_far: [f32; 4],
    pub(in crate::canvas_wgpu::scene) blend_start: [f32; 4],
    pub(in crate::canvas_wgpu::scene) bias_texel: [[f32; 4]; 4],
    pub(in crate::canvas_wgpu::scene) camera_forward: [f32; 4],
    pub(in crate::canvas_wgpu::scene) fade: [f32; 4],
    pub(in crate::canvas_wgpu::scene) counts: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(in crate::canvas_wgpu::scene) struct ShadowSliceSelector {
    pub(in crate::canvas_wgpu::scene) counts: [u32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) struct ShadowSliceKey {
    pub(in crate::canvas_wgpu::scene) family_slot: u32,
    pub(in crate::canvas_wgpu::scene) cascade_index: u32,
}

#[derive(Debug)]
pub(in crate::canvas_wgpu::scene) struct PreparedShadowFamily {
    pub(super) key: crate::canvas_wgpu::scene::shadow_families::ShadowFamilyKey,
    pub(super) cut_revision: u64,
    pub(super) anchors: [Option<super::fit::ShadowAnchor>; 4],
    pub(in crate::canvas_wgpu::scene) family_slot: u32,
    pub(in crate::canvas_wgpu::scene) params: ShadowCsmParams,
    pub(in crate::canvas_wgpu::scene) camera_mask: u32,
    pub(in crate::canvas_wgpu::scene) caster_mask: u32,
}
