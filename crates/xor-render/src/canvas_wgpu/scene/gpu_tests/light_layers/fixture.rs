//! 复用真实closed Context/主图与HDR回读，不改既有已通过专项。
pub(super) use super::super::scene_msaa::fixture::{Capture, Pending};
use super::*;
pub(super) const EXTENT: [u32; 2] = [64, 64];
pub(super) const MEMBERS: [u32; 4] = [0, 1, 1 << 16, (1 << 31) | 1];

pub(super) fn context(attributes: bool) -> Arc<GpuContext> {
    let context = super::super::data_layers::fixture::context(attributes);
    eprintln!(
        "E51 actual adapter={:?} features={:?} limits={:?} attributes={attributes} MDI={}",
        context.adapter().get_info(),
        context.device().features(),
        context.device().limits(),
        context.supports_multi_draw_indexed_indirect()
    );
    context
}
pub(super) fn config() -> ProductionRendererConfig {
    ProductionRendererConfig {
        gpu_visibility: true,
        gpu_mesh_lod: false,
        gpu_spatial_visibility: false,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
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
    super::super::data_layers::fixture::renderer(context, scene, assets, config)
}
pub(super) fn views() -> [RenderCanvasRequest; 1] {
    [RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        id: "e51-light-layers".into(),
        rect: PhysicalCanvasRect::new(0, 0, 64, 64),
        profile: RenderCanvasProfile::Game,
        clear_color: [0.0, 0.0, 0.0, 1.0],
        view_camera: None,
    }]
}
pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
) -> Result<Pending, crate::canvas_wgpu::CanvasRenderError> {
    super::super::scene_msaa::fixture::encode(renderer, context, EXTENT, &views(), 1, true, true)
}
pub(super) fn draw(renderer: &mut WgpuCanvasRenderer, context: &Arc<GpuContext>) -> Capture {
    encode(renderer, context).unwrap().submit(context)
}
pub(super) fn data() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = super::super::hdr_numerics::fixture();
    let base = scene.objects[0].clone();
    scene.objects = MEMBERS
        .into_iter()
        .enumerate()
        .map(|(index, bits)| {
            let mut object = base.clone();
            object.id = format!("member-{index}");
            object.position = [
                if index % 2 == 0 { -1.0 } else { 1.0 },
                if index / 2 == 0 { 1.0 } else { -1.0 },
                0.0,
            ];
            object.scale = [0.8; 3];
            object.lighting_layers = CanvasLayerMask::from_bits(bits);
            object.material.inline_surface.metallic = 0.1;
            object.material.inline_surface.roughness = 0.45;
            object.material.inline_surface.emissive_color = [0.12, 0.04, 0.08];
            object.material.inline_surface.emissive_strength = 0.2;
            object.material.inline_surface.base_color = [0.65, 0.45, 0.25, 1.0];
            if index == 2 {
                object.material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
                object.material.inline_textures.base_color = Some("alpha-pattern".into());
            }
            if index == 3 {
                object.material.inline_surface.alpha_mode = RenderAlphaMode::Blend;
                object.material.inline_surface.base_color[3] = 0.5;
            }
            object
        })
        .collect();
    let (_, alpha) = super::super::alpha_reference::fixture(false);
    assets.textures.extend(alpha.textures);
    let camera = scene.camera.as_mut().unwrap();
    camera.cull_mask = CanvasLayerMask::ALL;
    camera.projection = CanvasProjection::Orthographic {
        vertical_size: 4.0,
        near: 0.1,
        far: 100.0,
    };
    scene.lights.clear();
    for (index, bits) in [0, 1, 1 << 16, 1 << 31, u32::MAX].into_iter().enumerate() {
        let mut light = CanvasSceneLight::new(
            format!("lamp-{index}"),
            if index == 0 {
                CanvasLightKind::Directional
            } else if index % 2 == 0 {
                CanvasLightKind::Spot
            } else {
                CanvasLightKind::Point
            },
        );
        light.illumination_mask = CanvasLayerMask::from_bits(bits);
        light.shadow_caster_mask = CanvasLayerMask::from_bits(1 << 31);
        light.position = [0.0, 0.0, 2.0];
        light.direction = [0.0, 0.0, -1.0];
        light.range = 8.0;
        light.intensity = 1000.0;
        light.spot_outer_angle_degrees = 80.0;
        scene.lights.push(light);
    }
    (scene, assets)
}
pub(super) fn words(context: &Arc<GpuContext>, buffer: &wgpu::Buffer, label: &str) -> Vec<u32> {
    super::super::data_layers::fixture::words(context, buffer, label)
}
pub(super) fn save(label: &str, renderer: &WgpuCanvasRenderer, capture: &Capture) {
    super::super::data_layers::fixture::save(label, renderer, capture)
}
pub(super) fn equal(label: &str, actual: &Capture, reference: &Capture) {
    super::super::data_layers::fixture::equal(label, actual, reference)
}
pub(super) fn rect(bytes: &[u8], index: usize, stride: usize) -> Vec<u8> {
    let mut result = Vec::new();
    for y in index / 2 * 32..index / 2 * 32 + 32 {
        let first = (y * 64 + index % 2 * 32) * stride;
        result.extend_from_slice(&bytes[first..first + 32 * stride]);
    }
    result
}
pub(super) fn equal_object(label: &str, actual: &Capture, reference: &Capture, index: usize) {
    for (suffix, stride, a, r) in [
        ("rgba", 4, &actual.output, &reference.output),
        ("rgba16f", 8, &actual.hdr, &reference.hdr),
    ] {
        let a = rect(a, index, stride);
        let r = rect(r, index, stride);
        super::super::image::save(&format!("{label}-actual"), suffix, &a);
        super::super::image::save(&format!("{label}-reference"), suffix, &r);
        assert_eq!(a, r, "{label}实际对象区域{suffix}");
    }
}

/// 实际Attrs仅有VERTEX|COPY_DST，必须经GPU vertex fetch回读完整144B活行。
pub(super) fn attribute_words(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) -> Vec<u32> {
    super::attributes_probe::words(renderer, context, label)
}
