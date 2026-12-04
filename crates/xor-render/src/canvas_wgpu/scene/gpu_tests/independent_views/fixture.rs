//! 小型真实GPU入口与逐rect原件；同一Scene/Context共享，不用多renderer窗口代替。
pub(super) use super::super::scene_msaa::fixture::{Capture, Pending};
use super::*;
use crate::{
    canvas_scene::{
        CanvasGizmoMode, CanvasLayerMask, CanvasLightKind, CanvasProjection, CanvasSceneLight,
    },
    production::{RenderAlphaMode, SpatialAaMode},
};
pub(super) const EXTENT: [u32; 2] = [132, 100];

pub(super) fn context(attributes: bool) -> Arc<GpuContext> {
    let context = super::super::data_layers::fixture::context(attributes);
    eprintln!(
        "E50实际GPU：adapter={:?} features={:?} limits={:?} MDI={} attributes={attributes}",
        context.adapter().get_info(),
        context.device().features(),
        context.device().limits(),
        context.supports_multi_draw_indexed_indirect()
    );
    context
}

pub(super) fn data() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let mut scene = super::super::lod::fixture::scene();
    let assets = super::super::lod::fixture::assets();
    scene.objects[0].layers = CanvasLayerMask::from_bits(1);
    scene.objects[1].layers = CanvasLayerMask::from_bits(1 << 16);
    let mut selected = CanvasSceneObject::new("selected", CanvasSceneShape::Cube);
    selected.position = [1.0, -0.4, 0.0];
    selected.scale = [0.4; 3];
    selected.layers = CanvasLayerMask::from_bits(1 << 31);
    selected.selected = true;
    selected.material.inline_surface.unlit = true;
    selected.material.inline_surface.base_color = [0.1, 0.7, 0.2, 1.0];
    scene.objects.push(selected);
    for (index, z) in [-1.0, 1.0].into_iter().enumerate() {
        let mut blend = CanvasSceneObject::new(format!("blend-{index}"), CanvasSceneShape::Plane);
        blend.mesh_asset = Some("fine".into());
        blend.position = [0.0, 0.0, z];
        blend.scale = [0.8; 3];
        blend.layers = CanvasLayerMask::ALL;
        blend.material.inline_surface.alpha_mode = RenderAlphaMode::Blend;
        blend.material.inline_surface.unlit = true;
        blend.material.inline_surface.double_sided = true;
        blend.material.inline_surface.base_color = if index == 0 {
            [0.9, 0.1, 0.1, 0.5]
        } else {
            [0.1, 0.1, 0.9, 0.5]
        };
        scene.objects.push(blend);
    }
    scene.lights = (0..6)
        .map(|index| {
            let mut light = CanvasSceneLight::new(format!("light-{index}"), CanvasLightKind::Point);
            light.position = [index as f32 * 0.5 - 1.25, 0.5, 3.0];
            light.range = 8.0;
            light.intensity = 20.0;
            light
        })
        .collect();
    (scene, assets)
}

pub(super) fn views() -> Vec<RenderCanvasRequest> {
    let default = super::super::lod::fixture::scene().camera.unwrap();
    (0..4)
        .map(|slot| {
            let mut camera = default;
            camera.cull_mask =
                CanvasLayerMask::from_bits([u32::MAX, 1 | (1 << 31), u32::MAX, 0][slot]);
            if slot == 1 {
                camera.position = [0.0, 0.0, -8.0];
            }
            if slot >= 2 {
                camera.projection = CanvasProjection::Orthographic {
                    vertical_size: 8.0,
                    near: 0.1,
                    far: 100.0,
                };
            }
            RenderCanvasRequest {
                auxiliary_outputs: Default::default(),
                id: format!("independent-{slot}"),
                rect: PhysicalCanvasRect::new(
                    (slot as u32 % 2) * 66,
                    (slot as u32 / 2) * 50,
                    64,
                    48,
                ),
                profile: [
                    RenderCanvasProfile::Scene3D,
                    RenderCanvasProfile::Game,
                    RenderCanvasProfile::Scene3D,
                    RenderCanvasProfile::Cad,
                ][slot],
                clear_color: [0.02, 0.02, 0.02, 1.0],
                view_camera: Some(RenderViewCamera {
                    visibility_distance: Default::default(),
                    camera,
                    cut_revision: 1,
                }),
            }
        })
        .collect()
}

pub(super) fn config(lod: bool, producer: bool, aa: SpatialAaMode) -> ProductionRendererConfig {
    ProductionRendererConfig {
        gpu_mesh_lod: lod,
        gpu_occlusion_producer: producer,
        gpu_visibility: true,
        gpu_multi_draw: true,
        gpu_local_lights: true,
        gpu_local_light_depth: true,
        gpu_environment_ibl: false,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        spatial_aa: aa,
        mesh_lod_screen_error_pixels: 0.5,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(super) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_gizmo_mode(CanvasGizmoMode::Move);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}

pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
) -> Result<Pending, crate::canvas_wgpu::CanvasRenderError> {
    super::super::scene_msaa::fixture::encode(renderer, context, EXTENT, requests, 1, true, true)
}
pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
) -> Capture {
    encode(renderer, context, requests).unwrap().submit(context)
}
pub(super) fn rect_bytes(bytes: &[u8], rect: PhysicalCanvasRect, stride: usize) -> Vec<u8> {
    let mut output = Vec::with_capacity((rect.width * rect.height) as usize * stride);
    for y in rect.y..rect.y + rect.height {
        let first = (y as usize * EXTENT[0] as usize + rect.x as usize) * stride;
        output.extend_from_slice(&bytes[first..first + rect.width as usize * stride]);
    }
    output
}
pub(super) fn equal_rect(
    label: &str,
    actual: &Capture,
    reference: &Capture,
    rect: PhysicalCanvasRect,
) {
    let rect = rect.clipped(EXTENT[0], EXTENT[1]).unwrap();
    for (suffix, stride, actual, reference) in [
        ("rgba", 4, &actual.output, &reference.output),
        ("rgba16f", 8, &actual.hdr, &reference.hdr),
    ] {
        let a = rect_bytes(actual, rect, stride);
        let r = rect_bytes(reference, rect, stride);
        super::super::image::save(&format!("{label}-actual"), suffix, &a);
        super::super::image::save(&format!("{label}-reference"), suffix, &r);
        assert_eq!(a, r, "{label}实际逐view{suffix}");
    }
}
pub(super) fn words(context: &Arc<GpuContext>, buffer: &wgpu::Buffer, label: &str) -> Vec<u32> {
    let words = super::super::visibility::read_buffer(
        context.device(),
        context.queue(),
        buffer,
        0,
        buffer.size(),
    );
    super::super::image::save(label, "u32le", bytemuck::cast_slice(&words));
    words
}
pub(super) fn save(label: &str, renderer: &WgpuCanvasRenderer, capture: &Capture) {
    super::super::image::save(label, "rgba", &capture.output);
    super::super::image::save(label, "rgba16f", &capture.hdr);
    super::super::image::save(
        label,
        "json",
        &serde_json::to_vec_pretty(renderer.diagnostics()).unwrap(),
    );
}
