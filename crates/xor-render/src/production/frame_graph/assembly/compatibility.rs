//! 旧无设备图入口的合同适配；不用于真实帧资源编译。
use super::super::*;
use super::build_with_scene_resources;
use crate::{PassId, RenderGraph};
pub(in crate::production::frame_graph) fn build(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
) -> (RenderGraph, Vec<(PassId, ProductionPass)>) {
    build_batch(config, environment, None)
}

pub(in crate::production::frame_graph) fn build_batch(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
    batch: Option<&EnvironmentBatchGraphPlan>,
) -> (RenderGraph, Vec<(PassId, ProductionPass)>) {
    build_with_occlusion(config, environment, batch, OcclusionGraphState::Disabled)
}

pub(in crate::production::frame_graph) fn build_with_occlusion(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
    batch: Option<&EnvironmentBatchGraphPlan>,
    occlusion: OcclusionGraphState,
) -> (RenderGraph, Vec<(PassId, ProductionPass)>) {
    build_with_lod(
        config,
        environment,
        batch,
        occlusion,
        MeshLodGraphState::Disabled,
    )
}

pub(in crate::production::frame_graph) fn build_with_lod(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
    batch: Option<&EnvironmentBatchGraphPlan>,
    occlusion: OcclusionGraphState,
    mesh_lod: MeshLodGraphState,
) -> (RenderGraph, Vec<(PassId, ProductionPass)>) {
    build_with_geometry(config, environment, batch, occlusion, mesh_lod, &[])
}

pub(in crate::production::frame_graph) fn build_with_geometry(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
    batch: Option<&EnvironmentBatchGraphPlan>,
    occlusion: OcclusionGraphState,
    mesh_lod: MeshLodGraphState,
    geometry_pages: &[GeometryGraphPage],
) -> (RenderGraph, Vec<(PassId, ProductionPass)>) {
    build_with_scene_resources(
        config,
        environment,
        batch,
        occlusion,
        mesh_lod,
        geometry_pages,
        &[],
    )
}
