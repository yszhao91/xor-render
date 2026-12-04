//! 旧装配入口保持关闭目录，正式后端在末尾同版扩展实际灯资源。
use crate::production::frame_graph as fg;
use crate::{PassId, RenderGraph};
#[allow(clippy::too_many_arguments)]
pub(in crate::production::frame_graph) fn build_with_temporal_color_resources(
    config: fg::ProductionRendererConfig,
    environment: fg::EnvironmentGraphState,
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
    color: &fg::TemporalColorGraphLayout,
    sources: Option<fg::TemporalColorGraphSources>,
) -> (RenderGraph, Vec<(PassId, fg::ProductionPass)>) {
    super::build_with_local_light_directory_resources(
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
        color,
        sources,
        &fg::LocalLightDirectoryGraphLayout::default(),
    )
}
