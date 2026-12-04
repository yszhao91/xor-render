//! 官方KTX4.4.2真实探针的固定小作者链/块链；按原native证据独立建共享typed资产。
use super::*;
use sha2::{Digest, Sha256};
pub(super) fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = super::super::tangent_probe::fixture([1.0; 3], false, true, 1.0);
    scene.environment.mode = EnvironmentMode::Disabled;
    assets.textures = (0..5).map(texture).collect();
    let names = assets
        .textures
        .iter()
        .map(|t| Some(t.key.clone()))
        .collect::<Vec<_>>();
    let object = &mut scene.objects[0];
    object.cast_shadows = true;
    object.material.inline_textures = RenderMaterialTextures {
        anisotropy: None,
        sheen: None,
        transmission: None,
        volume: None,
        specular: None,

        coordinates: Default::default(),
        samplers: Default::default(),
        base_color: names[0].clone(),
        normal: names[1].clone(),
        metallic_roughness: names[2].clone(),
        occlusion: names[3].clone(),
        emissive: names[4].clone(),
        clearcoat: None,
    };
    object.material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
    object.material.inline_surface.alpha_cutoff = 0.45;
    object.material.inline_surface.emissive_color = [0.3, 0.2, 0.4];
    object.material.inline_surface.emissive_strength = 0.5;
    let mut opaque = object.clone();
    opaque.id = "e54-opaque".into();
    opaque.position = [0.65, 0.0, -0.15];
    opaque.scale = [0.5; 3];
    opaque.material.inline_surface.alpha_mode = RenderAlphaMode::Opaque;
    scene.objects.push(opaque);
    let mut light = CanvasSceneLight::new("e54-direction", CanvasLightKind::Directional);
    light.direction = [0.0, 0.0, -1.0];
    light.intensity = 1200.0;
    scene.lights = vec![light];
    (scene, assets)
}
fn texture(slot: usize) -> RenderTextureAsset {
    let srgb = slot == 0 || slot == 4;
    let (rgba, blocks, profile) = native(srgb);
    let mips = rgba
        .iter()
        .enumerate()
        .map(|(level, bytes)| RenderTextureMip {
            width: 8 >> level,
            height: 8 >> level,
            rgba8: Arc::from(*bytes),
        })
        .collect::<Vec<_>>();
    let encoded = blocks
        .iter()
        .enumerate()
        .map(|(level, bytes)| xor_asset::Bc7Mip {
            width: 8 >> level,
            height: 8 >> level,
            blocks: Arc::from(*bytes),
        })
        .collect::<Vec<_>>();
    let chain = xor_asset::CookedBc7Chain {
        author_mips_digest: xor_asset::author_digest(
            srgb,
            mips.iter().map(|m| (m.width, m.height, m.rgba8.as_ref())),
        )
        .unwrap(),
        encoder_profile_fingerprint: Sha256::digest(profile).into(),
        encoded_payload_digest: xor_asset::encoded_payload_digest(&encoded).unwrap(),
        mips: encoded,
    };
    let asset = RenderTextureAsset {
        key: format!("e54-slot-{slot}"),
        revision: 1,
        srgb,
        mips,
        cooked_bc7: Some(Arc::new(chain)),
        mip_provenance: None,
    };
    asset.validate().unwrap();
    asset
}
type NativeMips = [&'static [u8]; 4];
pub(super) fn native(srgb: bool) -> (NativeMips, NativeMips, &'static [u8]) {
    if srgb {
        (
            [
                include_bytes!("native/srgb/mip0.rgba8"),
                include_bytes!("native/srgb/mip1.rgba8"),
                include_bytes!("native/srgb/mip2.rgba8"),
                include_bytes!("native/srgb/mip3.rgba8"),
            ],
            [
                include_bytes!("native/srgb/mip0.bc7"),
                include_bytes!("native/srgb/mip1.bc7"),
                include_bytes!("native/srgb/mip2.bc7"),
                include_bytes!("native/srgb/mip3.bc7"),
            ],
            include_bytes!("native/srgb/encoder-profile.txt"),
        )
    } else {
        (
            [
                include_bytes!("native/linear/mip0.rgba8"),
                include_bytes!("native/linear/mip1.rgba8"),
                include_bytes!("native/linear/mip2.rgba8"),
                include_bytes!("native/linear/mip3.rgba8"),
            ],
            [
                include_bytes!("native/linear/mip0.bc7"),
                include_bytes!("native/linear/mip1.bc7"),
                include_bytes!("native/linear/mip2.bc7"),
                include_bytes!("native/linear/mip3.bc7"),
            ],
            include_bytes!("native/linear/encoder-profile.txt"),
        )
    }
}
