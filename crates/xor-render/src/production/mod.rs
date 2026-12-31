//! Production Renderer 1.0 的稳定、后端无关合同。
//!
//! GPU 具体实现位于 `canvas_wgpu`，本模块只定义配置、帧图、资产和诊断边界，
//! 供编辑器、运行时和自动化测试共同使用。

mod asset_package;
mod assets;
mod config;
mod post_process;
#[cfg_attr(
    not(feature = "wgpu-backend"),
    allow(
        unused_imports,
        reason = "保留原共享数据目录，具体后端消费者按feature编译"
    )
)]
pub(crate) use frame_graph::ScenePostGraphLayout;
mod diagnostics;
mod draw_count_memory;
mod environment_assets;
mod environment_diagnostics;
mod environment_parameters;
mod environment_preparation;
mod environment_progress;
mod environment_update;
mod frame_graph;
#[cfg(feature = "wgpu-backend")]
pub(crate) use frame_graph::{FinalGraphResources, WindGraphBuffer};
pub(crate) const CLOUD_FORMATION_BYTES: u64 = 32 * 32 * 32 * 4;
#[cfg_attr(
    not(feature = "wgpu-backend"),
    allow(
        unused_imports,
        reason = "同一CPU描述合同仍供GPU后端使用，不另建一套类型"
    )
)]
pub(crate) use frame_graph::{
    ComputeGraphBuffer, ComputeGraphCopy, ComputeGraphLayout, ComputeGraphResource,
    ComputeGraphTexture, ComputeGraphTextureCopy, FullscreenGraphLayout, FullscreenGraphStep,
};
mod geometry_memory;
pub(crate) mod hlod;
mod imported_material;
mod imported_mesh;
mod imported_mesh_lod;
mod lightmap_assets;
mod local_lighting;
mod local_shadows;
mod mask_coverage;
mod material;
mod material_library;
mod memory;
mod mesh_lod;
mod mesh_lod_memory;
pub mod model_bundle;
mod model_material;
mod occlusion;
mod preparation;
mod resident_texture_memory;
mod resource_diagnostics;
mod runtime_options;
mod scene_assets;
mod scene_msaa;
mod scene_table_memory;
mod screen_ao;
mod spatial;
mod spatial_aa;
mod spatial_maintenance;
mod specular_aa;
mod target_memory;
mod temporal_aa;
mod terrain;
mod texture_encoding;
mod texture_mip_usage;
mod texture_residency;
mod texture_residency_diagnostics;
mod timestamp_span;
mod timing;
mod upload_timing;
mod visibility_memory;

mod exports;
mod shadow_cascades;
pub use exports::*;

#[cfg(feature = "wgpu-backend")]
pub(crate) use frame_graph::{
    LightmapGraphLayout, LightmapGraphTexture, ParticleGraphBuffer, ParticleGraphEmitter,
    ParticleGraphLayout, ReflectionProbeGraphAccess, ReflectionProbeGraphFormat,
    ReflectionProbeGraphLayout, ReflectionProbeGraphResource,
};
