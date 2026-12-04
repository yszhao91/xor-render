//! 表达一张真实D2Array和两slab；allocation数字只在相同原账本域解释。
use super::super::ShadowCasterGraphBuffer;
/// 原Target账本的实际深度数组。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalShadowGraphTexture {
    pub allocation_id: u64,
    pub logical_bytes: u64,
    pub resolution: u32,
    pub layers: u32,
}
/// 原Target账本实际Uniform，stride包括设备对齐容量。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalShadowGraphBuffer {
    pub allocation_id: u64,
    pub logical_bytes: u64,
    pub stride: u64,
}
/// 同camera层政策的视口借用lookup行，未选灯无额外纹理读取。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalShadowGraphView {
    pub output_slot: u32,
    pub dynamic_offset: u32,
    pub family_count: u32,
}
/// NoRender/无选中family均是空图目录；启用时资源必须来自提前consume的真实票据。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalShadowGraphLayout {
    pub(super) depth: Option<LocalShadowGraphTexture>,
    pub(super) lookup: Option<LocalShadowGraphBuffer>,
    pub(super) raster: Option<LocalShadowGraphBuffer>,
    pub(super) views: Vec<LocalShadowGraphView>,
    pub(super) caster_buffers: Vec<ShadowCasterGraphBuffer>,
}
