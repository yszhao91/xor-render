//! 旧Motion入口保持字节与资源语义；新增颜色资源只由最后联合入口传入。
use crate::production::frame_graph as fg;
use crate::{PassId, RenderGraph};
use fg::{EnvironmentGraphState, ProductionPass, ProductionRendererConfig};
#[allow(clippy::too_many_arguments)]
pub(in crate::production::frame_graph) fn build_with_temporal_resources(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
    batch: Option<&fg::EnvironmentBatchGraphPlan>,
    occlusion: fg::OcclusionGraphState,
    mesh_lod: fg::MeshLodGraphState,
    geometry_pages: &[fg::GeometryGraphPage],
    shadow_families: &[fg::ShadowGraphFamily],
    materials: &fg::MaterialGraphLayout,
    casters: &fg::ShadowCasterGraphLayout,
    csm: &fg::ShadowCsmGraphLayout,
    count: &fg::DrawCountGraphLayout,
    auxiliary: &fg::AuxiliaryGraphLayout,
    temporal: &fg::TemporalGraphLayout,
) -> (RenderGraph, Vec<(PassId, ProductionPass)>) {
    super::build_with_temporal_color_resources(
        config,
        environment,
        batch,
        occlusion,
        mesh_lod,
        geometry_pages,
        shadow_families,
        materials,
        casters,
        csm,
        count,
        auxiliary,
        temporal,
        &fg::TemporalColorGraphLayout::default(),
        None,
    )
}
