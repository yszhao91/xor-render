//! 两个真实相机族与分布在各split的caster；reference只切生产GPU开关。
pub(in crate::canvas_wgpu::scene::gpu_tests) use super::super::scene_msaa::fixture::{
    Capture, Pending,
};
use super::*;
use crate::canvas_scene::{CanvasLightKind, CanvasProjection, CanvasSceneLight};
use crate::canvas_wgpu::CanvasRenderError;
pub(in crate::canvas_wgpu::scene::gpu_tests) const EXTENT: [u32; 2] = [130, 64];
pub(in crate::canvas_wgpu::scene::gpu_tests) fn context(attributes: bool) -> Arc<GpuContext> {
    super::super::data_layers::fixture::context(attributes)
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn scene() -> (CanvasSceneSnapshot, RenderAssetSnapshot)
{
    let (mut scene, assets) = super::super::alpha_reference::fixture(false);
    let mut mask = scene.objects.remove(0);
    mask.id = "csm-hidden-mask".into();
    mask.position = [1.0, 0.0, 15.0];
    mask.scale = [0.8; 3];
    mask.visible = false;
    mask.shadow_caster_policy = CanvasShadowCasterPolicy::CastWhenHidden;
    mask.material.inline_surface.double_sided = true;
    mask.material.inline_surface.alpha_mode = crate::production::RenderAlphaMode::Mask;
    mask.material.inline_surface.alpha_cutoff = 0.5;
    scene.objects = vec![mask];
    for (index, depth) in [5.0, 20.0, 32.0, 45.0].into_iter().enumerate() {
        let mut object = CanvasSceneObject::new(format!("split-{index}"), CanvasSceneShape::Cube);
        object.position = [if index % 2 == 0 { -1.0 } else { 1.0 }, 0.2, 20.0 - depth];
        object.scale = [1.5; 3];
        object.layers = CanvasLayerMask::from_bits(3);
        object.material.inline_surface.base_color = [0.55, 0.65, 0.75, 1.0];
        scene.objects.push(object);
    }
    let mut receiver = CanvasSceneObject::new("csm-receiver", CanvasSceneShape::Cube);
    receiver.position = [0.0, -2.0, -5.0];
    receiver.scale = [8.0, 0.2, 50.0];
    receiver.layers = CanvasLayerMask::from_bits(3);
    scene.objects.push(receiver);
    let mut offscreen = CanvasSceneObject::new("csm-outside-camera-layer", CanvasSceneShape::Cube);
    offscreen.position = [-2.0, 0.0, 10.0];
    offscreen.layers = CanvasLayerMask::from_bits(1 << 31);
    offscreen.shadow_caster_policy = CanvasShadowCasterPolicy::IgnoreCameraLayers;
    scene.objects.push(offscreen);
    let camera = scene.camera.as_mut().unwrap();
    camera.position = [0.0, 0.0, 20.0];
    camera.target = Some([0.0, 0.0, -10.0]);
    camera.projection = CanvasProjection::Orthographic {
        vertical_size: 10.0,
        near: 0.1,
        far: 80.0,
    };
    let mut sun = CanvasSceneLight::new("csm-sun", CanvasLightKind::Directional);
    sun.direction = [-0.3, -0.5, -1.0];
    sun.intensity = 10_000.0;
    scene.lights = vec![sun];
    (scene, assets)
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn requests(
    scene: &CanvasSceneSnapshot,
) -> Vec<RenderCanvasRequest> {
    (0..2)
        .map(|slot| {
            let mut camera = scene.camera.unwrap();
            camera.cull_mask = CanvasLayerMask::from_bits(1 << slot);
            if slot == 0 {
                camera.projection = CanvasProjection::Perspective {
                    vertical_fov_degrees: 46.0,
                    near: 0.1,
                    far: 80.0,
                };
            }
            RenderCanvasRequest {
                auxiliary_outputs: Default::default(),
                id: format!("csm-view-{slot}"),
                rect: PhysicalCanvasRect::new(slot * 66, 0, 64, 64),
                profile: RenderCanvasProfile::Game,
                view_camera: Some(RenderViewCamera {
                    visibility_distance: Default::default(),
                    camera,
                    cut_revision: 1,
                }),
                clear_color: [0.0, 0.0, 0.0, 1.0],
            }
        })
        .collect()
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn config(
    mode: DirectionalShadowMode,
    gpu: bool,
) -> ProductionRendererConfig {
    let mut config = super::super::data_layers::fixture::config();
    config.directional_shadow_mode = mode;
    config.shadow_cascades.max_distance = 50.0;
    config.shadow_quality = ShadowQuality::Low;
    config.gpu_visibility = gpu;
    config.gpu_mesh_lod = false;
    config.geometry_page_bytes = 1024;
    config
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn renderer(
    ctx: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    super::super::data_layers::fixture::renderer(ctx, scene, assets, config)
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
) -> Result<Pending, CanvasRenderError> {
    super::super::scene_msaa::fixture::encode(renderer, ctx, EXTENT, requests, 1, true, true)
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
) -> Capture {
    encode(renderer, ctx, requests).unwrap().submit(ctx)
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn equal(label: &str, a: &Capture, b: &Capture) {
    super::super::data_layers::fixture::equal(label, a, b);
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn save(
    label: &str,
    renderer: &WgpuCanvasRenderer,
    capture: &Capture,
) {
    super::super::data_layers::fixture::save(label, renderer, capture);
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn words(
    ctx: &Arc<GpuContext>,
    buffer: &wgpu::Buffer,
    label: &str,
) -> Vec<u32> {
    super::super::data_layers::fixture::words(ctx, buffer, label)
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn json(label: &str, value: serde_json::Value) {
    super::super::image::save(label, "json", &serde_json::to_vec_pretty(&value).unwrap());
}
