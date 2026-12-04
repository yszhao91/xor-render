//! 真实PNG/唯一Importer的两个normal owner及独立线性R/G作者槽。
use super::*;
use crate::production::{RenderNormalMomentAsset, RenderTextureAsset, RenderTextureMip};
pub(in crate::canvas_wgpu::scene::gpu_tests) fn data(
    payload: &xor_asset::TexturePayload,
) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = super::super::normal_moments::fixture::data(payload);
    // 原quad两三角分别成为两个连续primitive，仍共用完整作者VB/UV/Tangent。
    // Count对单bin依法回普通Indirect；真实测试必须自然生成长度至少2的同page原run。
    let first = &mut assets.meshes[0].submeshes[0];
    first.index_count = 3;
    let mut second = first.clone();
    second.index_start = 3;
    assets.meshes[0].submeshes.push(second);

    let mut coat = assets.textures[0].clone();
    coat.key = "independent-coat-normal".into();
    coat.revision = 2;
    assets.normal_statistics.push(RenderNormalMomentAsset {
        texture_key: coat.key.clone(),
        texture_revision: coat.revision,
        chain: payload.normal_statistics.as_ref().unwrap().clone(),
    });
    assets.textures.push(coat);
    for (key, rgba) in [
        ("coat-factor", [220, 7, 11, 255]),
        ("coat-roughness", [13, 175, 19, 255]),
    ] {
        assets.textures.push(RenderTextureAsset {
            key: key.into(),
            revision: 1,
            srgb: false,
            mip_provenance: Some(
                xor_asset::TextureMipProvenance::v1(xor_asset::TextureMipRecipe::LinearData)
                    .unwrap(),
            ),
            cooked_bc7: None,
            mips: vec![RenderTextureMip {
                width: 1,
                height: 1,
                rgba8: Vec::from(rgba).into(),
            }],
        });
    }
    let material = &mut scene.objects[0].material;
    material.use_inline = true;
    material.inline_surface.base_color = [0.2, 0.35, 0.7, 1.];
    material.inline_surface.roughness = 0.35;
    material.inline_surface.clearcoat = Some(xor_asset::ClearcoatParameters {
        factor: 0.9,
        roughness: 0.4,
        normal_scale: -1.3,
    });
    material.inline_textures.clearcoat = Some(xor_asset::MaterialClearcoatTextures {
        factor: Some("coat-factor".into()),
        roughness: Some("coat-roughness".into()),
        normal: Some("independent-coat-normal".into()),
        coordinates: xor_asset::ClearcoatTextureCoordinates {
            normal: Some(xor_asset::TextureUvTransform {
                tex_coord: 1,
                rotation: 0.4,
                scale: [-1., 0.75],
                offset: [0.125, -0.25],
            }),
            ..Default::default()
        },
        ..Default::default()
    });
    scene.lights[0].direction = [-0.45, 0.2, -1.];
    (scene, assets)
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn request() -> RenderCanvasRequest {
    super::super::normal_moments::fixture::request(EXTENT, RenderCanvasProfile::Game)
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    quality: SpecularAaMode,
    visible: bool,
    samples: SceneMsaaMode,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        specular_aa: quality,
        scene_msaa: samples,
        gpu_visibility: visible,
        gpu_multi_draw: visible,
        gpu_local_lights: false,
        gpu_environment_ibl: scene.environment.mode == EnvironmentMode::HdrIbl,
        shadow_quality: crate::production::ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Hidden);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}
