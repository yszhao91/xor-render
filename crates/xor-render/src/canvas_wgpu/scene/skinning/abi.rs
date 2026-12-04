//! 保留SceneVertex72；计算影响行64、姿态mat4 64与前位置16独立于实例表。
use bytemuck::{Pod, Zeroable};
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(in crate::canvas_wgpu::scene) struct InfluenceRow {
    pub joints: [u32; 4],
    pub weights: [f32; 8],
    /// physical vertex、palette base、morph header+1、primitive local vertex；无morph第三词为0。
    pub address: [u32; 4],
}
impl InfluenceRow {
    pub(super) fn new(vertex: u32, base: u32, source: xor_asset::ModelSkinVertex) -> Self {
        Self {
            joints: std::array::from_fn(|i| {
                u32::from(source.joints[i * 2]) | (u32::from(source.joints[i * 2 + 1]) << 16)
            }),
            weights: source.weights,
            address: [vertex, base, 0, 0],
        }
    }
    pub(super) fn rigid(vertex: u32, node: u32) -> Self {
        Self::new(
            vertex,
            node,
            xor_asset::ModelSkinVertex {
                joints: [0; 8],
                weights: [1., 0., 0., 0., 0., 0., 0., 0.],
            },
        )
    }
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct DispatchParams {
    pub words: [u32; 4],
}
