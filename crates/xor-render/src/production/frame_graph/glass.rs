//! 玻璃单层不透明背景的实际目录；描述不能替代后端成对owner。
mod access;
pub(super) use access::extend as extend_skin_base;
pub(in crate::production::frame_graph) use access::extend as extend_for_screen_ao;
mod api;
#[cfg(test)]
mod tests;
mod validation;
/// 按角色分账本：view属Target，draw与sampling属SceneTable，不跨域比较裸id。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlassGraphBuffer {
    pub allocation_id: u64,
    pub logical_bytes: u64,
    pub stride: u64,
}
/// 每视图独立背景，颜色完整mip链，深度只保存同视图不透明最近样本。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlassGraphView {
    pub output_slot: u32,
    pub rect: crate::canvas::PhysicalCanvasRect,
    pub extent: [u32; 2],
    pub mip_count: u32,
    pub color: super::AuxiliaryGraphTexture,
    pub depth: super::AuxiliaryGraphTexture,
}
/// 同未来TargetFramePlan实际票据，HDR为1×resolve，Depth可1×或4×。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlassGraphSources {
    pub extent: [u32; 2],
    pub samples: u32,
    pub hdr: super::AuxiliaryGraphTexture,
    pub depth: super::AuxiliaryGraphTexture,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GlassGraphLayout {
    views: Vec<GlassGraphView>,
    view_uniform: Option<GlassGraphBuffer>,
    draw_uniform: Option<GlassGraphBuffer>,
    sampling: Vec<GlassGraphBuffer>,
}
