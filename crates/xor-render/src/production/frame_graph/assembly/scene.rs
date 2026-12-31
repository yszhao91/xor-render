//! 实际几何/阴影/CSM资源访问；先拆原装配再扩资源域。
#[cfg(test)]
use super::super::{EnvironmentGraphState, ProductionPass, ProductionRendererConfig};
#[cfg(test)]
use crate::{PassId, RenderGraph};

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(in crate::production::frame_graph) fn build_with_shadow_csm_resources(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
    batch: Option<&super::super::EnvironmentBatchGraphPlan>,
    occlusion: super::super::OcclusionGraphState,
    mesh_lod: super::super::MeshLodGraphState,
    geometry_pages: &[super::super::GeometryGraphPage],
    shadow_families: &[super::super::ShadowGraphFamily],
    materials: &super::super::MaterialGraphLayout,
    casters: &super::super::ShadowCasterGraphLayout,
    csm: &super::super::ShadowCsmGraphLayout,
) -> (RenderGraph, Vec<(PassId, ProductionPass)>) {
    build_with_draw_count_resources(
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
        &super::super::DrawCountGraphLayout::default(),
    )
}
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(in crate::production::frame_graph) fn build_with_draw_count_resources(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
    batch: Option<&super::super::EnvironmentBatchGraphPlan>,
    occlusion: super::super::OcclusionGraphState,
    mesh_lod: super::super::MeshLodGraphState,
    geometry_pages: &[super::super::GeometryGraphPage],
    shadow_families: &[super::super::ShadowGraphFamily],
    materials: &super::super::MaterialGraphLayout,
    casters: &super::super::ShadowCasterGraphLayout,
    csm: &super::super::ShadowCsmGraphLayout,
    count: &super::super::DrawCountGraphLayout,
) -> (RenderGraph, Vec<(PassId, ProductionPass)>) {
    build_with_auxiliary_resources(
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
        &super::super::AuxiliaryGraphLayout::default(),
    )
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(in crate::production::frame_graph) fn build_with_auxiliary_resources(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
    batch: Option<&super::super::EnvironmentBatchGraphPlan>,
    occlusion: super::super::OcclusionGraphState,
    mesh_lod: super::super::MeshLodGraphState,
    geometry_pages: &[super::super::GeometryGraphPage],
    shadow_families: &[super::super::ShadowGraphFamily],
    materials: &super::super::MaterialGraphLayout,
    casters: &super::super::ShadowCasterGraphLayout,
    csm: &super::super::ShadowCsmGraphLayout,
    count: &super::super::DrawCountGraphLayout,
    auxiliary: &super::super::AuxiliaryGraphLayout,
) -> (RenderGraph, Vec<(PassId, ProductionPass)>) {
    build_with_scene_post_resources(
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
        &super::super::TemporalGraphLayout::default(),
        &super::super::TemporalColorGraphLayout::default(),
        None,
        &super::super::LocalLightDirectoryGraphLayout::default(),
        &super::super::ScenePostGraphLayout::default(),
    )
}

mod core;
pub(in crate::production::frame_graph) use core::build_with_scene_post_resources;
