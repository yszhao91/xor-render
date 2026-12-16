//! typed图片身份与作者因子在唯一桥中保留；不复用GPU或导入算法生成expected。
use super::super::RenderAlphaMode;
use super::*;
use xor_asset::{MaterialAlphaMode, TextureAlphaFilter, TextureMipRecipe, TextureNormalY};

fn source() -> MaterialData {
    let reference = |image, recipe| {
        Some(ModelTextureReference {
            uv_transform: Default::default(),
            sampler: Default::default(),
            image,
            recipe,
        })
    };
    MaterialData {
        anisotropy: None,
        sheen: None,
        name: "author".into(),
        clearcoat: None,
        specular: None,
        ior: None,
        transmission: None,
        volume: None,
        source_index: Some(7),
        base_color_texture: reference(
            2,
            TextureMipRecipe::Color {
                alpha: TextureAlphaFilter::Independent,
            },
        ),
        metallic_roughness_texture: reference(3, TextureMipRecipe::LinearData),
        normal_texture: reference(
            2,
            TextureMipRecipe::TangentNormal {
                source_y: TextureNormalY::Positive,
            },
        ),
        occlusion_texture: reference(3, TextureMipRecipe::LinearData),
        emissive_texture: reference(
            2,
            TextureMipRecipe::Color {
                alpha: TextureAlphaFilter::Independent,
            },
        ),
        base_color_factor: [0.25, 0.5, 0.75, 0.8],
        metallic_factor: 0.2,
        roughness_factor: 0.0,
        emissive_strength: None,
        emissive_factor: [0.3, 0.2, 0.1],
        double_sided: true,
        alpha_mode: MaterialAlphaMode::Mask,
        alpha_cutoff: 0.4,
        normal_scale: -6.0,
        occlusion_strength: 0.35,
    }
}

#[test]
fn typed_five_slot_identity_and_author_factors_survive_mapping() {
    let source = source();
    let material =
        material_from_model("model#material:7", 9, &source, |r| r.asset_key("model")).unwrap();
    assert_eq!(material.surface.roughness.to_bits(), 0.0f32.to_bits());
    assert_eq!(material.surface.normal_scale, -6.0);
    assert_eq!(material.surface.occlusion_strength, 0.35);
    assert_eq!(material.surface.base_color, source.base_color_factor);
    assert_eq!(material.surface.emissive_color, source.emissive_factor);
    assert_eq!(material.surface.emissive_strength, 1.0);
    assert_eq!(material.surface.alpha_mode, RenderAlphaMode::Mask);
    assert_eq!(material.surface.alpha_cutoff, 0.4);
    assert!(material.surface.double_sided);
    assert_eq!(material.textures.base_color, material.textures.emissive);
    assert_eq!(
        material.textures.metallic_roughness,
        material.textures.occlusion
    );
    assert_ne!(material.textures.base_color, material.textures.normal);
    assert_eq!(
        material.textures.normal.as_deref(),
        Some("model#image:2:normal-y-plus-v1")
    );
}

#[test]
fn resolver_failure_or_invalid_author_surface_cannot_publish_a_material() {
    let source = source();
    assert!(material_from_model("m", 1, &source, |_| Ok(String::new())).is_err());
    assert!(material_from_model("m", 1, &source, |_| Err(XorError::message("missing"))).is_err());
    let mut invalid = source;
    invalid.normal_scale = f32::INFINITY;
    assert!(material_from_model("m", 1, &invalid, |r| r.asset_key("model")).is_err());
}

#[test]
fn model_mask_probability_mapping_keeps_actual_cutoff_factor_and_explicit_mode() {
    let mut source = source();
    source.base_color_texture.as_mut().unwrap().recipe = TextureMipRecipe::Color {
        alpha: TextureAlphaFilter::mask_area_probability(
            source.alpha_cutoff,
            source.base_color_factor[3],
        )
        .unwrap(),
    };
    let material =
        material_from_model("model#material:7", 9, &source, |r| r.asset_key("model")).unwrap();
    assert_eq!(
        material.surface.mask_coverage,
        xor_asset::MaterialMaskCoverage::AreaHash
    );
    assert_eq!(
        material.surface.alpha_cutoff.to_bits(),
        source.alpha_cutoff.to_bits()
    );
    assert_eq!(material.surface.base_color, source.base_color_factor);
    assert!(material
        .textures
        .base_color
        .as_ref()
        .unwrap()
        .contains("color-alpha-area-v3"));
    assert!(!material
        .textures
        .emissive
        .as_ref()
        .unwrap()
        .contains("color-alpha-area-v3"));
}

#[test]
fn emitted_multiplier_is_independent_of_rgb_and_respects_scene_limit() {
    for value in [0.0, 1.65, 128.0, 129.0] {
        let mut source = source();
        source.emissive_strength = Some(value);
        let result = material_from_model("model#material:7", 9, &source, |r| r.asset_key("model"));
        if value > 128.0 {
            assert!(result.is_err());
        } else {
            let m = result.unwrap();
            assert_eq!(m.surface.emissive_color, source.emissive_factor);
            assert_eq!(m.surface.emissive_strength, value);
        }
    }
}
