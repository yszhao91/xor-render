//! 不替换Shader：真实PBR五槽/Normal/AlphaMask沿原主图。
pub(in crate::canvas_wgpu::scene::gpu_tests) use super::super::scene_msaa::fixture::{
    Capture, Pending,
};
use super::*;
pub(in crate::canvas_wgpu::scene::gpu_tests) fn config() -> ProductionRendererConfig {
    ProductionRendererConfig {
        gpu_visibility: false,
        gpu_mesh_lod: false,
        gpu_spatial_visibility: false,
        gpu_environment_ibl: false,
        gpu_local_lights: false,
        shadow_quality: ShadowQuality::Low,
        default_directional_light_when_empty: false,
        bloom: BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    }
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn data() -> (CanvasSceneSnapshot, RenderAssetSnapshot)
{
    let (mut scene, mut assets) = super::super::tangent_probe::fixture([1.; 3], false, false, 1.);
    // Preview保留环境漫反射，使AO槽采样差异也进入真实主图。
    scene.environment.mode = crate::canvas_scene::EnvironmentMode::Preview;
    let object = &mut scene.objects[0];
    object.cast_shadows = true;
    object.material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
    object.material.inline_surface.alpha_cutoff = 0.3;
    object.material.inline_surface.emissive_color = [0.7, 0.4, 0.9];
    object.material.inline_surface.emissive_strength = 1.;
    object.material.inline_textures = RenderMaterialTextures {
        base_color: Some("slot0".into()),
        normal: Some("slot1".into()),
        metallic_roughness: Some("slot2".into()),
        occlusion: Some("slot3".into()),
        emissive: Some("slot4".into()),
        ..Default::default()
    };
    // 单fragment覆盖多个作者texel；跨负/正UV用于S/T三种寻址。
    let mesh = &mut assets.meshes[0];
    let mut vertices = mesh.vertices.to_vec();
    for (v, uv) in vertices
        .iter_mut()
        .zip([[-2., -1.], [14., -1.], [-2., 15.]])
    {
        v.uv = uv;
    }
    mesh.vertices = vertices.into();
    assets.textures = (0..5)
        .map(|slot| RenderTextureAsset {
            key: format!("slot{slot}"),
            revision: 1,
            srgb: slot == 0 || slot == 4,
            mip_provenance: None,
            cooked_bc7: None,
            mips: (0..6)
                .map(|level| {
                    let size = 32 >> level;
                    let bytes = (0..size * size)
                        .flat_map(|i| {
                            let q = ((i % size) + (i / size)) % 2;
                            match slot {
                                0 => [
                                    if q == 0 { 245 } else { 40 },
                                    80 + level as u8 * 20,
                                    45,
                                    if q == 0 { 255 } else { 170 },
                                ],
                                1 => [if q == 0 { 160 } else { 96 }, 128, 245, 255],
                                2 => [
                                    255,
                                    if q == 0 { 35 } else { 220 },
                                    if q == 0 { 20 } else { 180 },
                                    255,
                                ],
                                3 => [if q == 0 { 50 } else { 245 }, 255, 255, 255],
                                _ => [
                                    60 + level as u8 * 25,
                                    if q == 0 { 240 } else { 35 },
                                    160,
                                    255,
                                ],
                            }
                        })
                        .collect::<Vec<_>>();
                    RenderTextureMip {
                        width: size,
                        height: size,
                        rgba8: bytes.into(),
                    }
                })
                .collect(),
        })
        .collect();
    let mut light = crate::canvas_scene::CanvasSceneLight::new(
        "sun",
        crate::canvas_scene::CanvasLightKind::Directional,
    );
    light.direction = [0., 0., -1.];
    light.intensity = 1000.;
    scene.lights = vec![light];
    (scene, assets)
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) -> WgpuCanvasRenderer {
    super::super::data_layers::fixture::renderer(context, scene, assets, config())
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    visible: bool,
) -> Result<Pending, crate::canvas_wgpu::CanvasRenderError> {
    let request = RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        id: "e63-five-samplers".into(),
        rect: PhysicalCanvasRect::new(0, 0, 64, 64),
        profile: RenderCanvasProfile::Game,
        clear_color: [0., 0., 0., 1.],
        view_camera: scene.camera.map(|camera| crate::canvas::RenderViewCamera {
            visibility_distance: Default::default(),
            camera,
            cut_revision: 0,
        }),
    };
    super::super::scene_msaa::fixture::encode(
        renderer,
        context,
        [64, 64],
        if visible {
            std::slice::from_ref(&request)
        } else {
            &[]
        },
        1,
        true,
        visible,
    )
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
) -> Capture {
    encode(renderer, context, scene, true)
        .unwrap()
        .submit(context)
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn save(label: &str, frame: &Capture) {
    super::super::image::save(label, "rgba8", &frame.output);
    super::super::image::save(label, "rgba16f", &frame.hdr);
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn equal(label: &str, a: &Capture, b: &Capture) {
    save(&format!("{label}-actual"), a);
    save(&format!("{label}-reference"), b);
    assert_eq!(a.output, b.output, "{label}实际RGBA8");
    assert_eq!(a.hdr, b.hdr, "{label}实际HDR");
    assert!(
        a.hdr
            .as_chunks::<8>()
            .0
            .iter()
            .filter(|p| p[..6].iter().any(|b| *b != 0))
            .count()
            > 100,
        "非空实际主图"
    );
}
