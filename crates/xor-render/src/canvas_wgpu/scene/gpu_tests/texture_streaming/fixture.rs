//! 正常公开renderer和真实PNG统计源；作者mip颜色不同使换尾实际可观察。
use super::*;
pub(super) const EXTENT: [u32; 2] = [97, 65];
pub(super) fn config(policy: MaterialTextureResidencyPolicy) -> ProductionRendererConfig {
    ProductionRendererConfig {
        material_texture_residency: policy,
        material_texture_streaming: MaterialTextureStreamingSettings {
            soft_budget_bytes: 2048,
            max_upload_bytes_per_frame: 512,
            texels_per_pixel: 1.,
            downshift_delay_frames: 2,
        },
        resident_texture_budget_bytes: 4096,
        upload_staging_budget_bytes: 1024 * 1024,
        gpu_visibility: false,
        gpu_mesh_lod: false,
        gpu_multi_draw: false,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        specular_aa: SpecularAaMode::GeometricAndTexture,
        default_directional_light_when_empty: false,
        shadow_quality: ShadowQuality::Disabled,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    }
}
pub(super) fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = super::super::tangent_probe::fixture([1.; 3], false, false, 1.);
    scene.environment.mode = EnvironmentMode::Disabled;
    scene.lights.clear();
    let object = &mut scene.objects[0];
    object.material.use_inline = true;
    object.material.inline_surface.emissive_color = [1.; 3];
    object.material.inline_surface.emissive_strength = 1.;
    object.material.inline_textures.normal = Some("revision-image".into());
    object.material.inline_textures.emissive = Some("stream-emissive".into());
    // 原合法非退化UV；并未把未知/常量UV密度硬猜成自动降级证据。
    let mesh = &mut assets.meshes[0];
    let mut vertices = mesh.vertices.to_vec();
    for (i, vertex) in vertices.iter_mut().enumerate() {
        vertex.uv = [[0., 0.], [1., 0.], [0.5, 1.]][i];
        vertex.normal = [0., 0., 1.];
        vertex.tangent = [1., 0., 0., 1.];
    }
    mesh.vertices = vertices.into();
    let actual = super::super::super::textures::normal_moment_test_assets(1);
    assets.textures = actual.textures;
    assets.normal_statistics = actual.normal_statistics;
    assets.textures.push(emissive(1));
    (scene, assets)
}
pub(super) fn emissive(revision: u64) -> crate::production::RenderTextureAsset {
    use crate::production::{RenderTextureAsset, RenderTextureMip};
    RenderTextureAsset {
        key: "stream-emissive".into(),
        revision,
        srgb: true,
        mip_provenance: None,
        cooked_bc7: None,
        mips: (0u8..4)
            .map(|level| {
                let size = 8u32 >> level;
                let color = if revision == 1 {
                    [35 + level * 40, 18 + level * 15, 5 + level * 8, 255]
                } else {
                    [10, 120 + level * 20, 50, 255]
                };
                RenderTextureMip {
                    width: size,
                    height: size,
                    rgba8: (0..size * size)
                        .flat_map(|_| color)
                        .collect::<Vec<u8>>()
                        .into(),
                }
            })
            .collect(),
    }
}
pub(super) fn request(size: f32) -> RenderCanvasRequest {
    RenderCanvasRequest {
        id: "auto-stream-main".into(),
        profile: RenderCanvasProfile::Game,
        rect: PhysicalCanvasRect::new(0, 0, EXTENT[0], EXTENT[1]),
        clear_color: [0., 0., 0., 1.],
        auxiliary_outputs: Default::default(),
        view_camera: Some(RenderViewCamera {
            cut_revision: 0,
            visibility_distance: Default::default(),
            camera: CanvasSceneCamera {
                cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
                position: [0., 0., 3.],
                rotation_degrees: [0.; 3],
                target: Some([0.; 3]),
                up: None,
                projection: CanvasProjection::Orthographic {
                    vertical_size: size,
                    near: 0.1,
                    far: 10.,
                },
            },
        }),
    }
}
pub(super) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}
