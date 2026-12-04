use super::*;

#[test]
fn texture_footprint_v10_rejects_hidden_modes_and_preserves_borrowed_budget_guards() {
    let limits = RenderAssetPackageLimits::default();
    let (assets, _) = fixture::package();
    let options = RuntimeRenderOptions::new(ProductionRendererConfig {
        specular_aa: SpecularAaMode::TextureFootprint,
        ..Default::default()
    })
    .unwrap();
    let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
    for mode in [0, 1, 2, 3] {
        let mut metadata = encoded.metadata().to_vec();
        metadata[260] = mode;
        let loaded = decode_render_asset_package(&metadata, encoded.payload(), limits).unwrap();
        assert_eq!(loaded.assets.normal_statistics.len(), 3);
        let minimal = encode_render_asset_package(&loaded.assets, &loaded.options, limits).unwrap();
        assert_eq!(
            fixture::version(minimal.metadata()),
            crate::production::RENDER_ASSET_PACKAGE_VERSION
        );
    }
    // 相同完整v9目录与kind5，旧版本唯一的新差异是配置值3，必须在该字段拒绝。
    for version in [8u32, 9] {
        let mut metadata = encoded.metadata().to_vec();
        metadata[8..12].copy_from_slice(&version.to_le_bytes());
        assert!(
            matches!(decode_render_asset_package(&metadata, encoded.payload(), limits),
            Err(RenderAssetPackageError::UnsupportedVersion(v)) if v == version)
        );
    }
    for mode in [4, 255] {
        let mut metadata = encoded.metadata().to_vec();
        metadata[260] = mode;
        assert!(decode_render_asset_package(&metadata, encoded.payload(), limits).is_err());
    }
    for (offset, value) in [
        (261, f32::NAN),
        (261, f32::INFINITY),
        (261, -0.01),
        (261, 0.251),
        (265, f32::NEG_INFINITY),
        (265, 1.001),
    ] {
        let mut metadata = encoded.metadata().to_vec();
        metadata[260] = 0;
        metadata[offset..offset + 4].copy_from_slice(&value.to_bits().to_le_bytes());
        assert!(
            decode_render_asset_package(&metadata, encoded.payload(), limits).is_err(),
            "v10关闭模式也不能隐藏非法预设"
        );
    }
    let exact = RenderAssetPackageLimits {
        max_decoded_payload_bytes: encoded.stats().decoded_unique_payload_bytes,
        ..limits
    };
    assert!(decode_render_asset_package(encoded.metadata(), encoded.payload(), exact).is_ok());
    let short = RenderAssetPackageLimits {
        max_decoded_payload_bytes: exact.max_decoded_payload_bytes - 1,
        ..limits
    };
    assert!(encode_render_asset_package(&assets, &options, short).is_err());
    assert!(decode_render_asset_package(encoded.metadata(), encoded.payload(), short).is_err());
    let (record, range) = fixture::record(encoded.metadata(), 5);
    let mut metadata = encoded.metadata().to_vec();
    metadata[record] = 6;
    assert!(decode_render_asset_package(&metadata, encoded.payload(), limits).is_err());
    let mut payload = encoded.payload().to_vec();
    payload[range.start + 19] = 128;
    let mut metadata = encoded.metadata().to_vec();
    fixture::refresh(&mut metadata, &payload, record, range);
    assert!(
        decode_render_asset_package(&metadata, &payload, limits).is_err(),
        "重签外层摘要仍必须借用预检拒绝旧统计算法的非法flags"
    );
    let directory = fixture::directory_start(encoded.metadata());
    let mut metadata = encoded.metadata().to_vec();
    metadata[directory + 16..directory + 24].copy_from_slice(&38u64.to_le_bytes());
    assert!(decode_render_asset_package(&metadata, encoded.payload(), limits).is_err());
    let mut metadata = encoded.metadata().to_vec();
    metadata[directory..directory + 4].copy_from_slice(&0u32.to_le_bytes());
    metadata.truncate(directory + 4);
    assert!(
        decode_render_asset_package(&metadata, encoded.payload(), limits).is_err(),
        "v10不消费旧统计也不能允许wire存在未引用kind5"
    );
    for end in [269, encoded.metadata().len() - 1] {
        assert!(
            decode_render_asset_package(&encoded.metadata()[..end], encoded.payload(), limits)
                .is_err()
        );
    }
    let mut metadata = encoded.metadata().to_vec();
    metadata.push(0);
    assert!(decode_render_asset_package(&metadata, encoded.payload(), limits).is_err());
    let mut metadata = encoded.metadata().to_vec();
    metadata[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(
        decode_render_asset_package(&metadata, encoded.payload(), limits),
        Err(RenderAssetPackageError::UnsupportedVersion(u32::MAX))
    ));
    let old = include_bytes!("../../fixtures/e53-v1.meta");
    let old_payload = include_bytes!("../../fixtures/e53-v1.bin");
    assert!(matches!(
        decode_render_asset_package(old, old_payload, limits),
        Err(RenderAssetPackageError::UnsupportedVersion(1))
    ));
}
