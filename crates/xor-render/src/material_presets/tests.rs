//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_metal_presets() {
    let gold = MetalPresets::gold();
    assert_eq!(gold.metallic, 1.0);
    assert!(gold.roughness < 0.5);

    let silver = MetalPresets::silver();
    assert_eq!(silver.metallic, 1.0);

    let copper = MetalPresets::copper();
    assert_eq!(copper.metallic, 1.0);

    let iron = MetalPresets::iron();
    assert_eq!(iron.metallic, 1.0);

    let aluminum = MetalPresets::aluminum();
    assert_eq!(aluminum.metallic, 1.0);

    let titanium = MetalPresets::titanium();
    assert_eq!(titanium.metallic, 1.0);

    let chrome = MetalPresets::chrome();
    assert_eq!(chrome.metallic, 1.0);
    assert!(chrome.roughness < 0.1);

    let brass = MetalPresets::brass();
    assert_eq!(brass.metallic, 1.0);
}

#[test]
fn test_dielectric_presets() {
    let plastic = DielectricPresets::plastic();
    assert_eq!(plastic.metallic, 0.0);

    let rubber = DielectricPresets::rubber();
    assert_eq!(rubber.metallic, 0.0);
    assert!(rubber.roughness > 0.8);

    let wood = DielectricPresets::wood();
    assert_eq!(wood.metallic, 0.0);

    let stone = DielectricPresets::stone();
    assert_eq!(stone.metallic, 0.0);

    let concrete = DielectricPresets::concrete();
    assert_eq!(concrete.metallic, 0.0);

    let ceramic = DielectricPresets::ceramic();
    assert_eq!(ceramic.metallic, 0.0);
    assert!(ceramic.roughness < 0.2);

    let leather = DielectricPresets::leather();
    assert_eq!(leather.metallic, 0.0);

    let fabric = DielectricPresets::fabric();
    assert_eq!(fabric.metallic, 0.0);
    assert!(fabric.roughness > 0.9);
}

#[test]
fn test_special_presets() {
    let glass = SpecialPresets::glass();
    assert_eq!(glass.metallic, 0.0);
    assert!(glass.roughness < 0.1);
    assert!(!glass.is_opaque());

    let water = SpecialPresets::water();
    assert_eq!(water.metallic, 0.0);
    assert!(!water.is_opaque());

    let ice = SpecialPresets::ice();
    assert_eq!(ice.metallic, 0.0);
    assert!(!ice.is_opaque());

    let skin = SpecialPresets::skin();
    assert_eq!(skin.metallic, 0.0);

    let emissive = SpecialPresets::emissive([1.0, 0.5, 0.0], 2.0);
    assert!(emissive.is_emissive());
    assert_eq!(emissive.emissive_strength, 2.0);

    let mirror = SpecialPresets::mirror();
    assert_eq!(mirror.metallic, 1.0);
    assert_eq!(mirror.roughness, 0.0);
}

#[test]
fn test_preset_albedo_ranges() {
    // Test that all presets have valid albedo values [0, 1]
    let presets = vec![
        MetalPresets::gold(),
        MetalPresets::silver(),
        DielectricPresets::plastic(),
        SpecialPresets::glass(),
    ];

    for preset in presets {
        assert!(preset.albedo[0] >= 0.0 && preset.albedo[0] <= 1.0);
        assert!(preset.albedo[1] >= 0.0 && preset.albedo[1] <= 1.0);
        assert!(preset.albedo[2] >= 0.0 && preset.albedo[2] <= 1.0);
        assert!(preset.albedo[3] >= 0.0 && preset.albedo[3] <= 1.0);
    }
}

#[test]
fn test_preset_parameter_ranges() {
    // Test that all presets have valid parameter ranges
    let presets = vec![
        MetalPresets::iron(),
        DielectricPresets::rubber(),
        SpecialPresets::water(),
    ];

    for preset in presets {
        assert!(preset.metallic >= 0.0 && preset.metallic <= 1.0);
        assert!(preset.roughness >= 0.0 && preset.roughness <= 1.0);
        assert!(preset.ao >= 0.0 && preset.ao <= 1.0);
    }
}
