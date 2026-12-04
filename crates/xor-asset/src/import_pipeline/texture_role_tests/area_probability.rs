//! 概率角色沿原规范身份和原参数校验准入，不改配方、wire或主资源身份。
use super::*;

#[test]
fn area_probability_role_keeps_canonical_identity_and_rejects_invalid_parameters() {
    let source = AssetId::from_u64(42);
    let probability = Recipe::Color {
        alpha: TextureAlphaFilter::mask_area_probability(0.4, 0.8).unwrap(),
    };
    let key = texture_role_asset_key(&source, probability).unwrap();
    assert_eq!(
        key,
        "asset:000000000000002a#role:color-alpha-area-v3:3ecccccd:3f4ccccd"
    );
    assert_eq!(
        texture_role_recipe_from_suffix(key.split_once('#').unwrap().1).unwrap(),
        probability
    );
    assert_eq!(
        resolved_texture_role_recipe(&ImportOptions::default(), probability).unwrap(),
        probability
    );
    for alpha in [
        TextureAlphaFilter::cutoff_coverage(0.4, 0.8).unwrap(),
        TextureAlphaFilter::mask_area_probability(0.6, 0.8).unwrap(),
        TextureAlphaFilter::mask_area_probability(0.4, 0.5).unwrap(),
    ] {
        assert_ne!(
            texture_role_asset_key(&source, Recipe::Color { alpha }).unwrap(),
            key
        );
    }
    for (cutoff_bits, alpha_factor_bits) in [
        (f32::NAN.to_bits(), 1.0f32.to_bits()),
        (0.4f32.to_bits(), f32::INFINITY.to_bits()),
        (0.4f32.to_bits(), 1.1f32.to_bits()),
        ((-0.0f32).to_bits(), 1.0f32.to_bits()),
    ] {
        let invalid = Recipe::Color {
            alpha: TextureAlphaFilter::MaskAreaProbability {
                cutoff_bits,
                alpha_factor_bits,
            },
        };
        assert!(texture_role_asset_key(&source, invalid).is_err());
        assert!(resolved_texture_role_recipe(&ImportOptions::default(), invalid).is_err());
    }
    for invalid in [
        Recipe::LegacyBytes,
        Recipe::Color {
            alpha: TextureAlphaFilter::StraightWeighted,
        },
    ] {
        assert!(texture_role_asset_key(&source, invalid).is_err());
    }
}
