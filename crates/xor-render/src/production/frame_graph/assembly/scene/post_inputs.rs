//! 既有内部Builder默认没有ScenePost；实际装配仍只调用同一个Core函数。
use crate::production::frame_graph::{
    self as fg, EnvironmentGraphState, ProductionPass, ProductionRendererConfig,
};
use crate::{PassId, RenderGraph};
#[allow(clippy::too_many_arguments)]
pub(in crate::production::frame_graph) fn build_with_local_light_directory_resources(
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
    color: &fg::TemporalColorGraphLayout,
    sources: Option<fg::TemporalColorGraphSources>,
    light_directory: &fg::LocalLightDirectoryGraphLayout,
) -> (RenderGraph, Vec<(PassId, ProductionPass)>) {
    super::core::build_with_scene_post_resources(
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
        light_directory,
        &fg::ScenePostGraphLayout::default(),
    )
}
