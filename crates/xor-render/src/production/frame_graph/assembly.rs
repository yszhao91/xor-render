//! 按真实生产 Pass 装配资源读写；关闭效果仍声明 Shader 实际读取的持久回退。

use super::ProductionPass;
#[cfg(test)]
use super::{EnvironmentGraphState, ProductionRendererConfig};
use crate::{AccessMode, PassDesc, PassId, RenderGraph, ResourceId};

#[cfg(test)]
mod compatibility;
#[cfg(test)]
pub(super) use compatibility::{
    build, build_batch, build_with_geometry, build_with_lod, build_with_occlusion,
};

#[allow(clippy::too_many_arguments)]
#[cfg(test)]
pub(super) fn build_with_scene_resources(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
    batch: Option<&super::EnvironmentBatchGraphPlan>,
    occlusion: super::OcclusionGraphState,
    mesh_lod: super::MeshLodGraphState,
    geometry_pages: &[super::GeometryGraphPage],
    shadow_families: &[super::ShadowGraphFamily],
) -> (RenderGraph, Vec<(PassId, ProductionPass)>) {
    build_with_material_resources(
        config,
        environment,
        batch,
        occlusion,
        mesh_lod,
        geometry_pages,
        shadow_families,
        &super::MaterialGraphLayout::default(),
    )
}

#[allow(clippy::too_many_arguments)]
#[cfg(test)]
pub(super) fn build_with_material_resources(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
    batch: Option<&super::EnvironmentBatchGraphPlan>,
    occlusion: super::OcclusionGraphState,
    mesh_lod: super::MeshLodGraphState,
    geometry_pages: &[super::GeometryGraphPage],
    shadow_families: &[super::ShadowGraphFamily],
    materials: &super::MaterialGraphLayout,
) -> (RenderGraph, Vec<(PassId, ProductionPass)>) {
    build_with_shadow_caster_resources(
        config,
        environment,
        batch,
        occlusion,
        mesh_lod,
        geometry_pages,
        shadow_families,
        materials,
        &super::ShadowCasterGraphLayout::default(),
    )
}

pub(super) mod scene;
#[cfg(test)]
pub(super) use scene::build_with_shadow_csm_resources;
#[allow(clippy::too_many_arguments)]
#[cfg(test)]
pub(super) fn build_with_shadow_caster_resources(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
    batch: Option<&super::EnvironmentBatchGraphPlan>,
    occlusion: super::OcclusionGraphState,
    mesh_lod: super::MeshLodGraphState,
    geometry_pages: &[super::GeometryGraphPage],
    shadow_families: &[super::ShadowGraphFamily],
    materials: &super::MaterialGraphLayout,
    casters: &super::ShadowCasterGraphLayout,
) -> (RenderGraph, Vec<(PassId, ProductionPass)>) {
    build_with_shadow_csm_resources(
        config,
        environment,
        batch,
        occlusion,
        mesh_lod,
        geometry_pages,
        shadow_families,
        materials,
        casters,
        &super::ShadowCsmGraphLayout::default(),
    )
}

pub(super) fn add_pass(
    graph: &mut RenderGraph,
    mapped: &mut Vec<(PassId, ProductionPass)>,
    pass: ProductionPass,
    inputs: Vec<(ResourceId, AccessMode)>,
    outputs: Vec<(ResourceId, AccessMode)>,
) {
    let id = graph.add_pass(PassDesc {
        id: PassId::new(0),
        name: format!("{pass:?}"),
        inputs,
        outputs,
    });
    mapped.push((id, pass));
}
