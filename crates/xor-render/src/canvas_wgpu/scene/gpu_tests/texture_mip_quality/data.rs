//! 五槽实际用途全部显式；TBN/UV沿原生产mesh，黄金Normal不再翻Y。
use super::*;

pub(super) fn scene(
    textures: Vec<RenderTextureAsset>,
) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = super::super::tangent_probe::fixture([1.0; 3], false, true, 1.0);
    scene.environment.mode = EnvironmentMode::Disabled;
    assets.textures = textures;
    let object = &mut scene.objects[0];
    object.id = "e55-five-slots".into();
    object.cast_shadows = true;
    object.material.inline_textures = RenderMaterialTextures {
        anisotropy: None,
        sheen: None,
        transmission: None,
        volume: None,
        specular: None,

        coordinates: Default::default(),
        samplers: Default::default(),
        base_color: Some(golden::key(0)),
        normal: Some(golden::key(1)),
        metallic_roughness: Some(golden::key(2)),
        occlusion: Some(golden::key(3)),
        emissive: Some(golden::key(4)),
        clearcoat: None,
    };
    object.material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
    object.material.inline_surface.alpha_cutoff = 0.45;
    object.material.inline_surface.emissive_color = [0.3, 0.2, 0.4];
    object.material.inline_surface.emissive_strength = 0.5;
    let mut light = CanvasSceneLight::new("e55-direction", CanvasLightKind::Directional);
    light.direction = [0.0, 0.0, -1.0];
    light.intensity = 1200.0;
    scene.lights = vec![light];
    (scene, assets)
}

pub(super) fn config() -> ProductionRendererConfig {
    ProductionRendererConfig {
        material_texture_residency: MaterialTextureResidencyPolicy::Full,
        material_texture_encoding: MaterialTextureEncodingPolicy::Rgba8,
        gpu_visibility: false,
        gpu_mesh_lod: false,
        gpu_spatial_visibility: false,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        default_directional_light_when_empty: false,
        shadow_quality: ShadowQuality::Low,
        bloom: BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// 只按冻结作者firsts裁尾；reference传手写黄金，负例传真实decode产物，均不读actual cache。
pub(super) fn author_tail(assets: &RenderAssetSnapshot) -> RenderAssetSnapshot {
    let mut result = assets.clone();
    for (texture, first) in result.textures.iter_mut().zip([1, 1, 2, 1, 1]) {
        assert!(texture.cooked_bc7.is_none());
        texture.mips = texture.mips[first..].to_vec();
        texture.revision = 2;
        assert_eq!(texture.mips.len(), 1);
        assert_eq!([texture.mips[0].width, texture.mips[0].height], [1, 1]);
    }
    result
}
