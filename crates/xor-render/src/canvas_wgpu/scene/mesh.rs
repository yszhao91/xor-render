//! Canvas 场景的共享几何、实例流与生产批次合同。

mod assembly;
mod asset_view;
mod draw_domain;
mod edge_order;
mod edges;
pub(in crate::canvas_wgpu::scene) use edges::unique_edges_bounded;
pub(super) mod geometry;
mod indirect_runs;
pub(in crate::canvas_wgpu::scene) mod lod;
mod lod_payload;
pub(in crate::canvas_wgpu::scene) mod paging;
mod primitives;
pub(in crate::canvas_wgpu::scene) mod transparent;
mod types;

#[cfg(test)]
pub(super) use assembly::build_scene;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use assembly::build_scene_with_assets;
pub(in crate::canvas_wgpu::scene) use assembly::build_scene_with_lightmaps;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use assembly::native_tests::line_asset as test_native_line_asset;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use assembly::native_tests::mixed::scene_assets as test_native_mixed_scene_assets;
pub(in crate::canvas_wgpu::scene) use asset_view::{ResolvedMeshLods, SceneMeshAssetView};
pub(in crate::canvas_wgpu::scene) use draw_domain::SceneDrawDomain;
pub(in crate::canvas_wgpu::scene) use edge_order::edge_tone;
pub(super) use geometry::append_mesh;
pub(in crate::canvas_wgpu::scene) use indirect_runs::{IndirectBatchRuns, IndirectRun, RouteRuns};
pub(in crate::canvas_wgpu::scene) use lod_payload::SceneLodPayload;
pub(in crate::canvas_wgpu::scene) use paging::{
    GeometryCpuPage, GeometryDrawAddress, GeometryPageExtent, GeometryPageSlot, LogicalLodGeometry,
    ScenePhysicalBin,
};
pub(super) use primitives::PrimitiveMeshes;
pub(super) use types::{SceneInstance, SceneVertex};
pub(in crate::canvas_wgpu::scene) mod patch_bounds;

mod batches;
mod native_draws;
mod storage;
pub(in crate::canvas_wgpu::scene) use batches::{SceneBatch, SceneEdgeBatch};
pub(in crate::canvas_wgpu::scene) use storage::SceneMesh;
