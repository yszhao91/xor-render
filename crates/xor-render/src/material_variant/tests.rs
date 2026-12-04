//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_material_variant_creation() {
    let variant = MaterialVariant::new("test");
    assert_eq!(variant.name, "test");
    assert!(variant.flags.is_empty());
}

#[test]
fn test_material_variant_add_flag() {
    let mut variant = MaterialVariant::new("test");
    variant.add_flag(MaterialVariantFlag::UseNormalMap);

    assert!(variant.has_flag(MaterialVariantFlag::UseNormalMap));
    assert_eq!(variant.flags.len(), 1);
}

#[test]
fn test_material_variant_remove_flag() {
    let mut variant = MaterialVariant::new("test");
    variant.add_flag(MaterialVariantFlag::UseNormalMap);
    variant.remove_flag(MaterialVariantFlag::UseNormalMap);

    assert!(!variant.has_flag(MaterialVariantFlag::UseNormalMap));
    assert!(variant.flags.is_empty());
}

#[test]
fn test_material_variant_hash_update() {
    let mut variant1 = MaterialVariant::new("test1");
    let mut variant2 = MaterialVariant::new("test2");

    variant1.add_flag(MaterialVariantFlag::UseNormalMap);
    variant2.add_flag(MaterialVariantFlag::UseNormalMap);

    assert_eq!(variant1.shader_hash, variant2.shader_hash);
}

#[test]
fn test_material_variant_shader_defines() {
    let mut variant = MaterialVariant::new("test");
    variant.add_flag(MaterialVariantFlag::UseNormalMap);
    variant.add_flag(MaterialVariantFlag::AlphaTest);

    let defines = variant.generate_shader_defines();

    assert_eq!(defines.get("USE_NORMAL_MAP"), Some(&"1".to_string()));
    assert_eq!(defines.get("ALPHA_TEST"), Some(&"1".to_string()));
    assert_eq!(defines.len(), 2);
}

#[test]
fn test_material_lod_from_distance() {
    assert_eq!(MaterialLodLevel::from_distance(5.0), MaterialLodLevel::High);
    assert_eq!(
        MaterialLodLevel::from_distance(25.0),
        MaterialLodLevel::Medium
    );
    assert_eq!(MaterialLodLevel::from_distance(75.0), MaterialLodLevel::Low);
    assert_eq!(
        MaterialLodLevel::from_distance(150.0),
        MaterialLodLevel::VeryLow
    );
}

#[test]
fn test_material_lod_texture_scale() {
    assert_eq!(MaterialLodLevel::High.texture_scale(), 1.0);
    assert_eq!(MaterialLodLevel::Medium.texture_scale(), 0.5);
    assert_eq!(MaterialLodLevel::Low.texture_scale(), 0.25);
    assert_eq!(MaterialLodLevel::VeryLow.texture_scale(), 0.125);
}

#[test]
fn test_material_lod_feature_disable() {
    let lod = MaterialLodLevel::Low;

    assert!(lod.should_disable_feature(MaterialVariantFlag::UseAOMap));
    assert!(lod.should_disable_feature(MaterialVariantFlag::UseNormalMap));
    assert!(!lod.should_disable_feature(MaterialVariantFlag::UseVertexColor));
}

#[test]
fn test_variant_manager_creation() {
    let manager = MaterialVariantManager::new();
    assert_eq!(manager.variant_count(), 0);
}

#[test]
fn test_variant_manager_get_or_create() {
    let mut manager = MaterialVariantManager::new();
    let flags = vec![MaterialVariantFlag::UseNormalMap];

    let variant = manager
        .get_or_create_variant(&flags, MaterialLodLevel::High)
        .unwrap();

    assert!(variant.has_flag(MaterialVariantFlag::UseNormalMap));
    assert_eq!(manager.variant_count(), 1);
}

#[test]
fn test_variant_manager_lod_filtering() {
    let mut manager = MaterialVariantManager::new();
    let flags = vec![
        MaterialVariantFlag::UseNormalMap,
        MaterialVariantFlag::UseAOMap,
    ];

    // High LOD应该包含所有标志
    let variant_high = manager
        .get_or_create_variant(&flags, MaterialLodLevel::High)
        .unwrap();
    assert!(variant_high.has_flag(MaterialVariantFlag::UseNormalMap));
    assert!(variant_high.has_flag(MaterialVariantFlag::UseAOMap));

    // Low LOD应该过滤掉某些标志
    let variant_low = manager
        .get_or_create_variant(&flags, MaterialLodLevel::Low)
        .unwrap();
    assert!(!variant_low.has_flag(MaterialVariantFlag::UseNormalMap));
    assert!(!variant_low.has_flag(MaterialVariantFlag::UseAOMap));
}

#[test]
fn test_variant_manager_usage_stats() {
    let mut manager = MaterialVariantManager::new();
    let flags = vec![MaterialVariantFlag::UseNormalMap];

    let variant = manager
        .get_or_create_variant(&flags, MaterialLodLevel::High)
        .unwrap();
    let hash = variant.shader_hash;

    assert_eq!(manager.get_usage(hash), 1);

    // 再次获取应该增加使用计数
    let _ = manager.get_or_create_variant(&flags, MaterialLodLevel::High);
    assert_eq!(manager.get_usage(hash), 2);
}

#[test]
fn test_variant_manager_cleanup() {
    let mut manager = MaterialVariantManager::new();

    // 创建两个变体，一个使用多次，一个使用一次
    let flags1 = vec![MaterialVariantFlag::UseNormalMap];
    let flags2 = vec![MaterialVariantFlag::UseAOMap];

    for _ in 0..5 {
        let _ = manager.get_or_create_variant(&flags1, MaterialLodLevel::High);
    }
    let _ = manager.get_or_create_variant(&flags2, MaterialLodLevel::High);

    assert_eq!(manager.variant_count(), 2);

    // 清理使用次数少于3的变体
    manager.cleanup_unused(3);

    assert_eq!(manager.variant_count(), 1);
}

#[test]
fn test_variant_manager_reset_stats() {
    let mut manager = MaterialVariantManager::new();
    let flags = vec![MaterialVariantFlag::UseNormalMap];

    let variant = manager
        .get_or_create_variant(&flags, MaterialLodLevel::High)
        .unwrap();
    let hash = variant.shader_hash;

    assert_eq!(manager.get_usage(hash), 1);

    manager.reset_stats();
    assert_eq!(manager.get_usage(hash), 0);
}

#[test]
fn test_variant_deduplication() {
    let mut manager = MaterialVariantManager::new();
    let flags = vec![MaterialVariantFlag::UseNormalMap];

    // 多次创建相同的变体应该返回同一个
    let _ = manager.get_or_create_variant(&flags, MaterialLodLevel::High);
    let _ = manager.get_or_create_variant(&flags, MaterialLodLevel::High);

    assert_eq!(manager.variant_count(), 1);
}

#[test]
fn test_lod_ordering() {
    assert!(MaterialLodLevel::High < MaterialLodLevel::Medium);
    assert!(MaterialLodLevel::Medium < MaterialLodLevel::Low);
    assert!(MaterialLodLevel::Low < MaterialLodLevel::VeryLow);
}
