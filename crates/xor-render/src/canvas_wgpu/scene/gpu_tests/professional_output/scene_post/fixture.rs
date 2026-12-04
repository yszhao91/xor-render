//! 几何沿原shared_surface；只改作者数值/配置，HDR与Depth从不替换。
use super::*;
use crate::canvas::{PhysicalCanvasRect, RenderViewCamera};
use crate::canvas_scene::{CanvasGizmoMode, EnvironmentMode};
pub(super) const EXTENT: [u32; 2] = [83, 35];
pub(super) fn scene(
    p: &project::Project,
    post: bool,
    authored_surface: bool,
) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = super::super::super::shared_surface::fixture::scene_assets();
    scene.environment.mode = EnvironmentMode::Disabled;
    scene.environment.post_process_material = post.then(|| p.post.key.clone());
    scene.objects.retain(|o| {
        o.material.inline_surface.alpha_mode != crate::production::RenderAlphaMode::Blend
    });
    for o in &mut scene.objects {
        if o.material.inline_surface.alpha_mode != crate::production::RenderAlphaMode::Mask {
            o.position[2] -= 2.5;
        }
        o.material.inline_surface.unlit = true;
        o.material.inline_surface.base_color = [0.0, 0.0, 0.0, 1.0];
        o.material.inline_surface.emissive_color = [1.0, 1.5, 2.5];
        o.material.inline_surface.emissive_strength = 1.0;
        if authored_surface {
            o.material.use_inline = false;
            o.material.inline_graph = None;
            o.material.slots = vec![p.surface.key.clone()];
        }
    }
    assets.materials.extend([p.post.clone(), p.surface.clone()]);
    (scene, assets)
}
pub(super) fn renderer(
    context: &Arc<xor_gpu::GpuContext>,
    p: &project::Project,
    samples: SceneMsaaMode,
    taa: TemporalAaMode,
    bloom: bool,
    post: bool,
    authored: bool,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        scene_msaa: samples,
        temporal_aa: taa,
        gpu_visibility: false,
        gpu_spatial_visibility: false,
        gpu_environment_ibl: false,
        gpu_local_lights: false,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        target_budget_bytes: 64 << 20,
        bloom: crate::production::BloomConfig {
            enabled: bloom,
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(config.scene_optional_pipeline_limit, 128);
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    let (scene, assets) = scene(p, post, authored);
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    renderer
}
pub(super) fn requests(renderer: &WgpuCanvasRenderer, cad: bool) -> Vec<RenderCanvasRequest> {
    let camera = renderer
        .scene_snapshot()
        .camera
        .map(|camera| RenderViewCamera {
            camera,
            cut_revision: 0,
            visibility_distance: Default::default(),
        });
    [RenderCanvasProfile::Game, RenderCanvasProfile::Cad]
        .into_iter()
        .enumerate()
        .filter(|(i, _)| cad || *i == 0)
        .map(|(i, profile)| RenderCanvasRequest {
            id: format!("post-view-{i}"),
            rect: PhysicalCanvasRect::new(3 + i as u32 * 40, 2, 37, 29),
            profile,
            clear_color: [0.125, 0.25, 0.5, 1.0],
            view_camera: camera,
            auxiliary_outputs: CanvasCaptureChannels::ALL.auxiliary_outputs(),
        })
        .collect()
}
pub(super) fn set_post(
    renderer: &mut WgpuCanvasRenderer,
    p: &project::Project,
    enabled: bool,
    authored: bool,
) {
    let (scene, _) = scene(p, enabled, authored);
    renderer.set_scene(&scene);
}
pub(super) fn settle(renderer: &mut WgpuCanvasRenderer, context: &Arc<xor_gpu::GpuContext>) {
    super::super::fixture::wait(context, None);
    drop(renderer.upload_pool.begin(context.device()).unwrap());
}
pub(super) fn post_work(renderer: &WgpuCanvasRenderer) -> Option<RenderWorkStats> {
    renderer
        .diagnostics()
        .cpu_pass_timings
        .iter()
        .find(|p| p.pass == ProductionPass::AuthorScenePost)
        .map(|p| p.work)
}
pub(super) fn pool(renderer: &WgpuCanvasRenderer) -> Value {
    let p = renderer.scene.target_pool.snapshot();
    json!({"created":p.created_textures,"reused":p.reused_textures,"cached":p.cached_bytes,"idle":p.idle_bytes})
}
