//! 复用真实PNG和两个primitive；各三槽自己的采样/UV及作者角色。
use super::*;
use crate::production::{RenderTextureAsset, RenderTextureMip};
pub(super) fn data(
    payload: &xor_asset::TexturePayload,
) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = super::super::clearcoat::data::data(payload);
    for (key, srgb, rgba) in [
        ("layer-direction", false, [245, 163, 220, 255]),
        ("layer-sheen-color", true, [190, 137, 72, 255]),
        ("layer-sheen-roughness", false, [3, 17, 61, 173]),
    ] {
        assets.textures.push(RenderTextureAsset {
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
                width: 1,
                height: 1,
                rgba8: Vec::from(rgba).into(),
            }],
        });
    }
    let m = &mut scene.objects[0].material;
    m.inline_surface.anisotropy = Some(xor_asset::AnisotropyParameters {
        strength: 0.75,
        rotation: 0.4,
    });
    m.inline_surface.sheen = Some(xor_asset::SheenParameters {
        color: [0.6, 0.4, 0.2],
        roughness: 0.65,
    });
    let uv = xor_asset::TextureUvTransform {
        tex_coord: 1,
        rotation: 0.3,
        scale: [-0.75, 1.25],
        offset: [0.125, -0.25],
    };
    m.inline_textures.anisotropy = Some(xor_asset::MaterialAnisotropyTextures {
        texture: Some("layer-direction".into()),
        coordinates: xor_asset::AnisotropyTextureCoordinates { texture: Some(uv) },
        ..Default::default()
    });
    m.inline_textures.sheen = Some(xor_asset::MaterialSheenTextures {
        color: Some("layer-sheen-color".into()),
        roughness: Some("layer-sheen-roughness".into()),
        coordinates: xor_asset::SheenTextureCoordinates {
            color: Some(uv),
            roughness: Some(uv),
        },
        ..Default::default()
    });
    (scene, assets)
}
pub(super) fn request() -> RenderCanvasRequest {
    super::super::clearcoat::data::request()
}
pub(super) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    visible: bool,
    samples: SceneMsaaMode,
) -> WgpuCanvasRenderer {
    super::super::clearcoat::data::renderer(
        context,
        scene,
        assets,
        SpecularAaMode::GeometricAndTexture,
        visible,
        samples,
    )
}
pub(super) fn ready(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
    hdr: bool,
) -> capture::Capture {
    for attempt in 0..128 {
        let actual = capture::draw(renderer, context, &request(), &format!("{label}-{attempt}"));
        let d = &renderer.diagnostics().environment;
        if d.sheen_energy_ready && (!hdr || d.sheen_environment_ready) {
            return actual;
        }
    }
    panic!("真实E/Charlie必须有限128帧Ready，不能以fallback零表当已完成");
}
