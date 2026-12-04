//! 原作者两族/分页/共享Cube与真实纹理Mask；reference只切实际生产GPU开关。
pub(super) use super::super::scene_msaa::fixture::Capture;
use super::*;
use crate::canvas_scene::{CanvasLightKind, CanvasProjection, CanvasSceneLight};
pub(super) const EXTENT: [u32; 2] = [130, 64];

pub(super) fn context(attributes: bool) -> Arc<GpuContext> {
    let c = super::super::data_layers::fixture::context(attributes);
    eprintln!(
        "E57实际设备 attributes={attributes} {:?} features={:?} limits={:?}",
        c.adapter().get_info(),
        c.device().features(),
        c.device().limits()
    );
    c
}

pub(super) fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, assets) = super::super::alpha_reference::fixture(false);
    let mut mask = scene.objects.remove(0);
    mask.id = "hidden-mask".into();
    mask.visible = false;
    mask.selected = true;
    mask.layers = CanvasLayerMask::ALL;
    mask.shadow_caster_policy = CanvasShadowCasterPolicy::CastWhenHidden;
    mask.position = [0.9, 0.0, 1.0];
    mask.scale = [0.45; 3];
    mask.material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
    mask.material.inline_surface.alpha_cutoff = 0.5;
    mask.material.inline_surface.double_sided = true;
    let mut receiver = CanvasSceneObject::new("receiver", CanvasSceneShape::Cube);
    receiver.scale = [8.0, 8.0, 0.2];
    receiver.layers = CanvasLayerMask::from_bits(3);
    receiver.material.inline_surface.base_color = [0.8, 0.8, 0.8, 1.0];
    let mut ignore = CanvasSceneObject::new("ignore-layer", CanvasSceneShape::Cube);
    ignore.position = [-0.9, 0.0, 1.0];
    ignore.scale = [0.7; 3];
    ignore.layers = CanvasLayerMask::from_bits(1 << 31);
    ignore.shadow_caster_policy = CanvasShadowCasterPolicy::IgnoreCameraLayers;
    let mut ordinary = ignore.clone();
    ordinary.id = "camera-only".into();
    ordinary.position = [0.0, 1.1, 1.0];
    ordinary.layers = CanvasLayerMask::from_bits(2);
    ordinary.shadow_caster_policy = CanvasShadowCasterPolicy::CameraVisible;
    let mut hidden = ignore.clone();
    hidden.id = "hidden-opaque".into();
    hidden.visible = false;
    hidden.selected = true;
    hidden.layers = CanvasLayerMask::from_bits(3);
    hidden.shadow_caster_policy = CanvasShadowCasterPolicy::CastWhenHidden;
    hidden.position = [-1.2, -1.1, 1.0];
    hidden.material.inline_surface.unlit = true;
    hidden.material.inline_surface.base_color = [1.0, 0.0, 0.0, 1.0];
    let mut outside = ignore.clone();
    outside.id = "outside-main-frustum".into();
    outside.position = [6.0, 0.0, 1.0];
    outside.layers = CanvasLayerMask::from_bits(3);
    outside.shadow_caster_policy = CanvasShadowCasterPolicy::CameraVisible;
    let mut blend = ignore.clone();
    blend.id = "blend-no-caster".into();
    blend.position = [0.0, -1.2, 1.0];
    blend.material.inline_surface.alpha_mode = RenderAlphaMode::Blend;
    let mut disabled = ignore.clone();
    disabled.id = "cast-disabled".into();
    disabled.cast_shadows = false;
    disabled.position = [1.3, 1.3, 1.0];
    let mut removed = ignore.clone();
    removed.id = "render-disabled".into();
    removed.renderable = false;
    removed.shadow_caster_policy = CanvasShadowCasterPolicy::CastWhenHidden;
    let mut default_hidden = ignore.clone();
    default_hidden.id = "hidden-default-absent".into();
    default_hidden.visible = false;
    default_hidden.shadow_caster_policy = CanvasShadowCasterPolicy::CameraVisible;
    scene.objects = vec![
        receiver,
        mask,
        ignore,
        ordinary,
        hidden,
        outside,
        blend,
        disabled,
        removed,
        default_hidden,
    ];
    let camera = scene.camera.as_mut().unwrap();
    camera.position = [0.0, 0.0, 8.0];
    camera.target = Some([0.0; 3]);
    camera.projection = CanvasProjection::Orthographic {
        vertical_size: 10.0,
        near: 0.1,
        far: 100.0,
    };
    let mut sun = CanvasSceneLight::new("caster-sun", CanvasLightKind::Directional);
    sun.direction = [-0.4, -0.5, -1.0];
    sun.intensity = 10_000.0;
    // 投影并不ANDillumination；所有物件light membership仍为默认1。
    sun.illumination_mask = CanvasLayerMask::NONE;
    sun.shadow_caster_mask = CanvasLayerMask::from_bits(1);
    scene.lights = vec![sun];
    (scene, assets)
}

pub(super) fn views(scene: &CanvasSceneSnapshot) -> Vec<RenderCanvasRequest> {
    (0..2)
        .map(|slot| {
            let mut camera = scene.camera.unwrap();
            camera.cull_mask = CanvasLayerMask::from_bits(1 << slot);
            RenderCanvasRequest {
                auxiliary_outputs: Default::default(),
                id: format!("e57-view-{slot}"),
                rect: PhysicalCanvasRect::new(slot * 66, 0, 64, 64),
                profile: if slot == 0 {
                    RenderCanvasProfile::Scene3D
                } else {
                    RenderCanvasProfile::Game
                },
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

pub(super) fn config(gpu: bool, lod: bool) -> ProductionRendererConfig {
    ProductionRendererConfig {
        gpu_visibility: gpu,
        gpu_mesh_lod: lod,
        gpu_occlusion_producer: false,
        shadow_quality: ShadowQuality::Low,
        geometry_page_bytes: 1024,
        ..super::super::data_layers::fixture::config()
    }
}

pub(super) fn renderer(
    ctx: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    cfg: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    super::super::data_layers::fixture::renderer(ctx, scene, assets, cfg)
}
pub(super) fn draw(
    r: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    views: &[RenderCanvasRequest],
) -> Capture {
    super::super::scene_msaa::fixture::encode(r, ctx, EXTENT, views, 1, true, true)
        .unwrap()
        .submit(ctx)
}
pub(super) fn equal(label: &str, a: &Capture, b: &Capture) {
    super::super::data_layers::fixture::equal(label, a, b);
}
pub(super) fn save(label: &str, r: &WgpuCanvasRenderer, a: &Capture) {
    super::super::data_layers::fixture::save(label, r, a);
}
pub(super) fn words(ctx: &Arc<GpuContext>, b: &wgpu::Buffer, label: &str) -> Vec<u32> {
    super::super::data_layers::fixture::words(ctx, b, label)
}
pub(super) fn json(label: &str, v: serde_json::Value) {
    super::super::image::save(label, "json", &serde_json::to_vec_pretty(&v).unwrap());
}
