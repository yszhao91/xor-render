//! Canvas 内的 Production Renderer 1.0 GPU 执行器。

use self::lighting::SceneLighting;
use self::mesh::{PrimitiveMeshes, SceneMesh};
use self::pipeline::ScenePipelines;
use self::post::PostProcessor;

mod alpha_coverage;
mod author_targets;
mod bounds;
mod compute_resources;
pub(in crate::canvas_wgpu) use bounds::query_bounds as selection_aabb;
pub(in crate::canvas_wgpu) mod cpu_preparation;
mod draw;
mod draw_count;
mod draw_count_frame;
mod draw_routes;
mod edge_pass;
mod environment;
mod environment_execution;
mod environment_frame;
mod execution;
mod fog;
mod frame_graph_plan;
mod gizmo_mesh;
mod glass;
mod hlod;
mod interaction_feedback;
mod lightmap_source_metadata;
mod native_lines;
pub(in crate::canvas_wgpu) use hlod::{world::HlodWorldSourcePlan, HlodFrameInputs, HlodFramePlan};
mod gpu_scene;
#[cfg(test)]
mod gpu_tests;
mod gpu_timing;
mod initialization;
mod instance_binding;
mod instance_buffers;
mod instance_updates;
mod instances;
mod light_clusters;
mod light_tables;
mod lighting;
mod lighting_bindings;
mod local_lighting;
mod local_shadow_frame;
mod local_shadows;
mod lod_frame;
pub(super) mod lod_readback;
mod material_graph_plan;
#[cfg(feature = "gpu-diagnostics")]
pub(in crate::canvas_wgpu) mod material_probe;
pub(in crate::canvas_wgpu) mod material_programs;
mod materials;
mod post_settings;
mod split_light;
mod surface_memo;
pub(in crate::canvas_wgpu) use materials::lightmap::{LightmapFramePlan, LightmapSceneInputs};
pub(in crate::canvas_wgpu) use resources::SceneResourceBase;
pub(in crate::canvas_wgpu) use textures::{
    LightmapGpuPlan, TexturePhysicalGraphPlan, TexturePlanMode,
};
mod mesh;
mod occlusion;
mod occlusion_consumer;
mod occlusion_frame;
mod parameters;
mod particles;
mod pipeline;
mod post;
pub(in crate::canvas_wgpu) use post::author::AuthorPostPlan;
pub(in crate::canvas_wgpu) mod cloud_volume;
mod post_pipeline;
mod preparation;
mod program_preparation;
mod recovery;
pub(in crate::canvas_wgpu) mod reference_meshes;
mod resource_diagnostics;
mod resources;
pub(in crate::canvas_wgpu) mod screen_ao;
mod shadow_cache;
mod shadow_cascades;
mod shadow_caster_frame;
mod shadow_casters;
mod shadow_draw_routes;
mod shadow_families;
mod shadow_frame;
mod shadow_geometry_frame;
mod shadow_pass;
mod shared_surface_stats;
pub(in crate::canvas_wgpu) mod shelter;
mod skinning;
mod wind;
pub(in crate::canvas_wgpu) use wind::ownership::WindFramePlan;
mod sky_bindings;
mod state;
mod stats;
mod surface_ordered;
mod surface_output_borrow;
mod surface_outputs;
mod surface_pass;
pub(in crate::canvas_wgpu) mod targets;
mod temporal;
pub(in crate::canvas_wgpu) use particles::ParticleFramePlan;
mod temporal_reactive;
mod terrain;
mod texture_residency;
mod texture_streaming_stats;
mod textures;
pub(in crate::canvas_wgpu) use textures::TextureStreamingPlan;
mod transparent;
mod upload_timing;
mod vertex_attributes;
mod vertex_layout;
mod view_params;
mod view_uniforms;
pub(super) mod visibility;
pub(in crate::canvas_wgpu) use visibility::{SpatialFramePlan, SpatialMaintenancePlan};

const MAX_VIEWPORTS: usize = 16;
#[cfg(test)]
pub(in crate::canvas_wgpu) use environment::EnvironmentTestOutputs;
pub(in crate::canvas_wgpu) use environment::{
    CookPipelines, EnvironmentFramePlan, EnvironmentPlanInputs, EnvironmentPlanningBase,
    EnvironmentProbePlan, SceneProbeInputs, SceneSheenPlan,
};
pub(in crate::canvas_wgpu) use frame_graph_plan::{
    FinalGraphInputs, GraphOwners, SceneFrameGraphPlan,
};
pub(in crate::canvas_wgpu) use lod_frame::{LodFrameInputs, SceneLodPlan};
pub(in crate::canvas_wgpu) use occlusion_frame::{OcclusionFrameInputs, SceneOcclusionPlan};
use parameters::SceneParams;
pub(super) use parameters::SCENE_PARAMS_SIZE;
pub(super) use preparation::elapsed_ns;
pub(in crate::canvas_wgpu) use program_preparation::SceneProgramDemand;
pub(in crate::canvas_wgpu) use program_preparation::{
    checked_async as checked_program_creation_async,
    checked_profiled_async as checked_program_creation_profiled_async,
};
pub(in crate::canvas_wgpu) use recovery::RecoveryInputs;
pub(in crate::canvas_wgpu) use resources::{
    AssetUploadPlan, MaterialTextureUploadPlan, SceneUpdatePlan, SceneUpdateRequest,
    TargetFramePlan, TextureStreamingFrameBudget,
};
pub(in crate::canvas_wgpu) use shadow_caster_frame::SceneShadowCasterPlan;
pub(in crate::canvas_wgpu) use shadow_geometry_frame::ShadowGeometryFramePlan;
pub(super) use state::SceneRenderer;
use state::{SceneResourceUpdateStats, TargetBindings};
pub(in crate::canvas_wgpu) use temporal::{TemporalColorInputs, TemporalFrameInputs};

pub(in crate::canvas_wgpu) use draw_count_frame::SceneDrawCountPlan;
pub(in crate::canvas_wgpu) use glass::GlassFramePlan;
pub(in crate::canvas_wgpu) use local_lighting::LightFramePlan;
pub(in crate::canvas_wgpu) use local_shadows::LocalShadowFramePlan;
pub(in crate::canvas_wgpu) use screen_ao::ScreenAoFramePlan;
pub(in crate::canvas_wgpu) use shadow_cache::ShadowCacheFrame;
pub(in crate::canvas_wgpu) use shadow_families::ShadowFamiliesPlan;
pub(in crate::canvas_wgpu) use skinning::SkinningFramePlan;
pub(in crate::canvas_wgpu) use surface_outputs::SceneSurfacePlan;
pub(in crate::canvas_wgpu) use temporal::SceneTemporalPlan;

mod output_capture;
