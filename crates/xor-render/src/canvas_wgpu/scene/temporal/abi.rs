//! 新历史ABI独立于Scene640、Vertex72和原实例144B；不增加实例顶点列。
use bytemuck::{Pod, Zeroable};

pub(super) const SOURCE_BYTES: u64 = std::mem::size_of::<PreviousMotionSource>() as u64;
pub(super) const VIEW_BYTES: u64 = std::mem::size_of::<MotionViewUniform>() as u64;
pub(super) const CAPTURE_BYTES: u64 = 16;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(super) struct PreviousMotionSource {
    pub model: [[f32; 4]; 4],
    /// Storage前三词为原ObjectRef.xyz，w为通过当前meta/model校验的1或0。
    /// Attributes只使用model，余下80B保持原实例原件，不能解释为ObjectRef/LOD。
    pub identity: [u32; 4],
    pub lod_levels: [u32; 16],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(super) struct MotionViewUniform {
    pub previous_view_projection: [[f32; 4]; 4],
    /// actual/cropped VP直接对应当前raster local UV；atlas平移不能制造运动。
    pub current_uv_transform: [f32; 4],
    pub previous_uv_transform: [f32; 4],
    /// view有效、旧logical ID对应的slot、当前slot、当前实际LOD是否参与。
    pub flags: [u32; 4],
    /// 当前LOD source_count、Storage=1/Attributes=0、logical draw总行数、0。
    pub reserved: [u32; 4],
}
impl MotionViewUniform {
    pub(super) fn invalid(slot: u32, sources: u32, storage: bool, lod: u32) -> Self {
        Self {
            previous_view_projection: [[0.0; 4]; 4],
            current_uv_transform: [1.0, 1.0, 0.0, 0.0],
            previous_uv_transform: [1.0, 1.0, 0.0, 0.0],
            flags: [0, 0, slot, lod],
            reserved: [0, u32::from(storage), sources, 0],
        }
    }
}
