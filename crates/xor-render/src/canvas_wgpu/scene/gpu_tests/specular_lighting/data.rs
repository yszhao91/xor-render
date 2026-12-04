//! 公共Render纹理的真实Data.A/Color.RGB；独立UV1/UV0与sampler不进入图片身份。
use super::*;
pub(super) fn texture(
    key: &str,
    srgb: bool,
    rgba: Vec<u8>,
    width: u32,
    height: u32,
) -> RenderTextureAsset {
    RenderTextureAsset {
        key: key.into(),
        revision: 1,
        srgb,
        cooked_bc7: None,
        mip_provenance: Some(
            xor_asset::TextureMipProvenance::v1(if srgb {
                xor_asset::TextureMipRecipe::Color {
                    alpha: xor_asset::TextureAlphaFilter::Independent,
                }
            } else {
                xor_asset::TextureMipRecipe::LinearData
            })
            .unwrap(),
        ),
        mips: vec![RenderTextureMip {
            width,
            height,
            rgba8: rgba.into(),
        }],
    }
}
pub(super) fn data(
    payload: &xor_asset::TexturePayload,
) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = super::super::clearcoat::data::data(payload);
    scene.objects[0].material.inline_surface.metallic = 0.2;
    scene.objects[0].material.inline_surface.roughness = 0.55;
    scene.objects[0].material.inline_surface.ior = Some(1.8);
    scene.objects[0].material.inline_surface.specular = Some(xor_asset::SpecularParameters {
        factor: 0.7,
        color: [0.4, 1.5, 0.8],
    });
    let coordinate = xor_asset::TextureUvTransform {
        tex_coord: 1,
        offset: [0.125, 0.25],
        scale: [-1., 0.75],
        rotation: 0.4,
    };
    scene.objects[0].material.inline_textures.specular =
        Some(xor_asset::MaterialSpecularTextures {
            factor: Some("specular-factor".into()),
            color: Some("specular-color".into()),
            coordinates: xor_asset::SpecularTextureCoordinates {
                factor: Some(coordinate),
                color: Some(xor_asset::TextureUvTransform {
                    offset: [0.25, 0.125],
                    scale: [0.5, 1.],
                    ..Default::default()
                }),
            },
            ..Default::default()
        });
    assets.textures.push(texture(
        "specular-factor",
        false,
        vec![0, 0, 0, 64, 0, 0, 0, 255, 0, 0, 0, 128, 0, 0, 0, 192],
        2,
        2,
    ));
    assets.textures.push(texture(
        "specular-color",
        true,
        vec![
            0, 255, 255, 255, 255, 255, 255, 255, 255, 0, 255, 255, 255, 255, 0, 255,
        ],
        2,
        2,
    ));
    (scene, assets)
}
pub(super) fn request() -> RenderCanvasRequest {
    super::super::clearcoat::data::request()
}
pub(super) fn config(
    quality: SpecularAaMode,
    visible: bool,
    samples: SceneMsaaMode,
) -> ProductionRendererConfig {
    ProductionRendererConfig {
        specular_aa: quality,
        scene_msaa: samples,
        gpu_visibility: visible,
        gpu_multi_draw: visible,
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
    r.set_assets(assets);
    r.set_scene(scene);
    r.set_display_style(CanvasDisplayStyle::Shaded);
    r.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Hidden);
    r
}
