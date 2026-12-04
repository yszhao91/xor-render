use super::*;
#[test]
fn current_normal_modes_preserve_other_fields_and_reject_old_packages() {
    let limits = RenderAssetPackageLimits::default();
    let old_metadata = include_bytes!("../fixtures/e53-v1.meta");
    let old_payload = include_bytes!("../fixtures/e53-v1.bin");
    assert!(matches!(
        decode_render_asset_package(old_metadata, old_payload, limits),
        Err(RenderAssetPackageError::UnsupportedVersion(1))
    ));
    let options = RuntimeRenderOptions::new(ProductionRendererConfig {
        specular_aa: SpecularAaMode::Geometric,
        ..Default::default()
    })
    .unwrap();
    let v8 =
        encode_render_asset_package(&RenderAssetSnapshot::default(), &options, limits).unwrap();
    assert_eq!(
        fixture::version(v8.metadata()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert_eq!(v8.metadata().len(), 344);
    let options = RuntimeRenderOptions::new(ProductionRendererConfig {
        specular_aa: SpecularAaMode::GeometricAndTexture,
        ..Default::default()
    })
    .unwrap();
    let v9 =
        encode_render_asset_package(&RenderAssetSnapshot::default(), &options, limits).unwrap();
    let mut expected = v8.metadata().to_vec();
    expected[260] = 2;
    assert_eq!(v9.metadata(), expected);
    assert_eq!(v9.payload(), v8.payload());
    let loaded = decode_render_asset_package(v9.metadata(), v9.payload(), limits).unwrap();
    assert_eq!(
        loaded.options.renderer_config().specular_aa,
        SpecularAaMode::GeometricAndTexture
    );
    assert!(loaded.assets.normal_statistics.is_empty());
    let mut hidden = v9.metadata().to_vec();
    hidden[8..12].copy_from_slice(&8u32.to_le_bytes());
    assert!(decode_render_asset_package(&hidden, v9.payload(), limits).is_err());
    for mode in [4, 255] {
        let mut unknown = v9.metadata().to_vec();
        unknown[260] = mode;
        assert!(decode_render_asset_package(&unknown, v9.payload(), limits).is_err());
    }
    let mut unsupported = v9.metadata().to_vec();
    unsupported[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(
        decode_render_asset_package(&unsupported, v9.payload(), limits),
        Err(RenderAssetPackageError::UnsupportedVersion(u32::MAX))
    ));
}
