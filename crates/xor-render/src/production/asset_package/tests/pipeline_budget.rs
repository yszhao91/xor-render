//! 产品Default可变，历史wire容量不可变；冻结夹具独立于当前编码器。
use super::*;

fn version(metadata: &[u8]) -> u32 {
    u32::from_le_bytes(metadata[8..12].try_into().unwrap())
}

#[test]
fn frozen_v2_is_rejected_and_requires_project_rebuild() {
    // 独立封存：历史150B配置、PreferBc7、空资产；不从当前Default/writer构造期望值。
    let metadata = include_bytes!("fixtures/legacy-v2-budget64.meta");
    let limits = RenderAssetPackageLimits::default();
    assert_eq!(metadata.len(), 80 + 150);
    assert!(matches!(
        decode_render_asset_package(metadata, &[], limits),
        Err(RenderAssetPackageError::UnsupportedVersion(2))
    ));
}

#[test]
fn current_optional_pipeline_budget_preserves_default_and_explicit_limits() {
    let assets = RenderAssetSnapshot::default();
    let limits = RenderAssetPackageLimits::default();
    assert_eq!(
        RuntimeRenderOptions::default()
            .renderer_config()
            .scene_optional_pipeline_limit,
        128
    );
    for limit in [0, 64, 128, u32::MAX] {
        let options = RuntimeRenderOptions::new(ProductionRendererConfig {
            scene_optional_pipeline_limit: limit,
            ..Default::default()
        })
        .unwrap();
        let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
        assert_eq!(
            version(encoded.metadata()),
            crate::production::RENDER_ASSET_PACKAGE_VERSION
        );
        let loaded =
            decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
        assert_eq!(
            loaded
                .options
                .renderer_config()
                .scene_optional_pipeline_limit,
            limit
        );
        assert_eq!(loaded.options, options);
        let again = encode_render_asset_package(&loaded.assets, &loaded.options, limits).unwrap();
        assert_eq!(again.metadata(), encoded.metadata());
        assert_eq!(again.payload(), encoded.payload());
    }
}
