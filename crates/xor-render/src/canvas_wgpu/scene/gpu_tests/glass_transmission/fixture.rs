//! 原共同平面来源；source A明确声明，背景由真正opaque主图写入。
use super::*;
pub(in crate::canvas_wgpu::scene::gpu_tests) fn data() -> (CanvasSceneSnapshot, RenderAssetSnapshot)
{
    let (mut scene, mut assets) = super::super::shared_surface::fixture::scene_assets();
    scene.objects.retain(|o| {
        o.id == "front-original" || o.id == "back-original" || o.id == "back-secondary"
    });
    scene.lights.clear();
    scene.environment.mode = EnvironmentMode::Disabled;
    for object in &mut scene.objects {
        object.material.use_inline = true;
        object.material.inline_textures = Default::default();
        object.material.inline_surface = Default::default();
        object.material.inline_surface.alpha_mode = RenderAlphaMode::Opaque;
        object.material.inline_surface.metallic = 0.;
        object.material.inline_surface.roughness = 0.04;
        if object.id == "front-original" {
            object.material.inline_surface.base_color = [1.; 4];
            object.material.inline_surface.ior = Some(1.);
            object.material.inline_surface.transmission =
                Some(xor_asset::TransmissionParameters { factor: 1. });
        } else {
            object.scale = [1.2, 1.2, 1.];
            object.material.inline_surface.base_color = [0.25, 0.5, 0.75, 1.];
            object.material.inline_surface.unlit = true;
        }
    }
    assets.textures.clear();
    assets.mesh_lods.clear();
    for mesh in &mut assets.meshes {
        for sub in &mut mesh.submeshes {
            sub.volume_transform = Some(xor_asset::ModelVolumeTransform::identity());
        }
    }
    (scene, assets)
}
pub(super) fn texture(key: &str, pixel: [u8; 4]) -> RenderTextureAsset {
    RenderTextureAsset {
        key: key.into(),
        revision: 1,
        srgb: false,
        cooked_bc7: None,
        mip_provenance: None,
        mips: vec![RenderTextureMip {
            width: 1,
            height: 1,
            rgba8: Arc::from(pixel),
        }],
    }
}
pub(super) fn config(samples: SceneMsaaMode, quality: SpecularAaMode) -> ProductionRendererConfig {
    ProductionRendererConfig {
        scene_msaa: samples,
        specular_aa: quality,
        gpu_visibility: false,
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
    let mut r = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    r.set_display_style(CanvasDisplayStyle::Shaded);
    r.set_gizmo_mode(CanvasGizmoMode::Hidden);
    r.set_assets(assets);
    r.set_scene(scene);
    r
}
pub(super) fn request() -> RenderCanvasRequest {
    RenderCanvasRequest {
        id: "e78-optical".into(),
        rect: PhysicalCanvasRect::new(0, 0, EXTENT[0], EXTENT[1]),
        profile: RenderCanvasProfile::Game,
        clear_color: [0., 0., 0., 1.],
        auxiliary_outputs: CanvasAuxiliaryOutputs {
            normal_roughness: true,
            object_id: true,
            ..Default::default()
        },
        view_camera: None,
    }
}
