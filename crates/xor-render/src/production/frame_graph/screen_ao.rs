//! 已准入Surface和AO同一target域目录；Graph不是第二资源owner。
mod access;
mod api;
mod validation;
use super::AuxiliaryGraphTexture;
use crate::canvas::PhysicalCanvasRect;
/// 同真实动态slab票据与物理stride，不能拿160B逻辑行猜capacity。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenAoGraphUniform {
    pub allocation_id: u64,
    pub logical_bytes: u64,
    pub stride: u64,
}
/// 实际非CAD视图，rect约束所有AO和滤波textureLoad。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenAoGraphView {
    pub output_slot: u32,
    pub rect: PhysicalCanvasRect,
}
/// 所有纹理均来自同未来target计划；默认不导入资源或Pass。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScreenAoGraphLayout {
    extent: [u32; 2],
    views: Vec<ScreenAoGraphView>,
    raw: Option<AuxiliaryGraphTexture>,
    filtered: Option<AuxiliaryGraphTexture>,
    uniform: Option<ScreenAoGraphUniform>,
}

/// 局部影末尾装配借同已准入AO目录，完整保留原Surface→AO→主图依赖。
pub(in crate::production::frame_graph) fn extend_for_local_shadows(
    graph: crate::RenderGraph,
    mapped: Vec<(crate::PassId, super::ProductionPass)>,
    layout: &ScreenAoGraphLayout,
    auxiliary: &super::AuxiliaryGraphLayout,
) -> Result<
    (
        crate::RenderGraph,
        Vec<(crate::PassId, super::ProductionPass)>,
    ),
    super::ProductionGraphError,
> {
    access::extend(graph, mapped, layout, auxiliary)
}
