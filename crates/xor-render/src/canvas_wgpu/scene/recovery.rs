//! 全部取消后的恢复事务：先完整计划和准入，再重建实际资源。
mod commit;
mod hlod;
mod lightmap;
mod methods;
mod particles;
mod plan;
mod reflection_probes;
mod scene_post;
mod texture_streaming;

use super::{
    local_lighting::LightFramePlan,
    resources::{AssetUploadPlan, SceneResourcePlan, TargetFramePlan},
    EnvironmentFramePlan,
};
use crate::{
    canvas_scene::{CanvasGizmoMode, CanvasSceneSnapshot},
    canvas_wgpu::{views::FrameViewsPlan, CanvasRenderError},
    production::RenderAssetSnapshot,
};

/// 同一render调用的权威来源；计划期间不发布任何GPU或CPU缓存变更。
#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu) struct RecoveryInputs<'a> {
    pub assets: &'a RenderAssetSnapshot,
    pub scene: &'a CanvasSceneSnapshot,
    pub views: &'a FrameViewsPlan,
    pub extent: [u32; 2],
    pub gizmo_mode: CanvasGizmoMode,
    pub display_style: crate::canvas_scene::CanvasDisplayStyle,
    pub max_chunk_bytes: u64,
    pub lightmap_source: Option<xor_asset::LightmapBakeSourceProof>,
    pub named_parameter_replay: &'a [(u64, u64)],
    pub environment_replay: crate::canvas_wgpu::uploads::EnvironmentReplaySnapshot,
}

/// 各资源域预留与空基线对象计划一起存活；任一拒绝自动退还未来分配。
pub(in crate::canvas_wgpu) struct SceneRecoveryPlan {
    lightmap: super::materials::lightmap::LightmapFramePlan,
    assets: AssetUploadPlan,
    scene: SceneResourcePlan,
    lights: LightFramePlan,
    environment: EnvironmentFramePlan,
    sheen: super::SceneSheenPlan,
    probes: super::EnvironmentProbePlan,
    main_layers: super::pipeline::MainLayerDemand,
    targets: TargetFramePlan,
    shadows: super::shadow_families::ShadowFamiliesPlan,
    shadow_geometry: super::ShadowGeometryFramePlan,
    casters: super::SceneShadowCasterPlan,
    occlusion: super::SceneOcclusionPlan,
    lod: super::SceneLodPlan,
    draw_count: super::draw_count_frame::SceneDrawCountPlan,
    surface_outputs: super::surface_outputs::SceneSurfacePlan,
    glass: super::glass::GlassFramePlan,
    screen_ao: super::screen_ao::ScreenAoFramePlan,
    local_shadows: super::LocalShadowFramePlan,
    graph: super::SceneFrameGraphPlan,
    /// 完整暂存准入量，已经包含帧Uniform固定余量。
    pub staging_bytes_total: u64,
}
