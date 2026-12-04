use super::*;
#[test]
fn normal_moment_v9_real_importer_restores_aliases_and_exact_logical_budget() {
    let (assets, options) = fixture::package();
    let limits = RenderAssetPackageLimits::default();
    let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
    assert_eq!(
        fixture::version(encoded.metadata()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let logical = assets.normal_statistics[0].chain.logical_bytes().unwrap();
    let raw = assets.textures[0]
        .mips
        .iter()
        .map(|m| m.rgba8.len() as u64)
        .sum::<u64>();
    let wire = assets.normal_statistics[0]
        .chain
        .encoded_byte_len()
        .unwrap();
    assert_eq!(
        encoded.stats().byte_bank_count,
        assets.textures[0].mips.len() as u32 + 2
    );
    assert_eq!(encoded.stats().payload_bytes, raw + 2 * wire);
    assert_eq!(
        encoded.stats().decoded_unique_payload_bytes,
        raw + 2 * logical
    );
    assert_ne!(wire, logical, "不能用wire目录/摘要替代真实decoded两面费用");
    let exact = RenderAssetPackageLimits {
        max_decoded_payload_bytes: raw + 2 * logical,
        ..limits
    };
    let loaded = decode_render_asset_package(encoded.metadata(), encoded.payload(), exact).unwrap();
    assert_eq!(loaded.stats.decoded_unique_payload_bytes, raw + 2 * logical);
    let pairs = &loaded.assets.normal_statistics;
    assert!(Arc::ptr_eq(&pairs[0].chain, &pairs[1].chain));
    assert!(!Arc::ptr_eq(&pairs[0].chain, &pairs[2].chain));
    assert_eq!(*pairs[0].chain, *pairs[2].chain);
    for pair in pairs {
        let author = loaded.assets.texture(&pair.texture_key).unwrap();
        pair.validate_against_author(author).unwrap();
    }
    assert!(Arc::ptr_eq(
        &loaded.assets.textures[0].mips[0].rgba8,
        &loaded.assets.textures[1].mips[0].rgba8
    ));
    let again = encode_render_asset_package(&loaded.assets, &loaded.options, exact).unwrap();
    assert_eq!(again.metadata(), encoded.metadata());
    assert_eq!(again.payload(), encoded.payload());
    let too_small = RenderAssetPackageLimits {
        max_decoded_payload_bytes: raw + 2 * logical - 1,
        ..limits
    };
    assert!(encode_render_asset_package(&assets, &options, too_small).is_err());
    assert!(decode_render_asset_package(encoded.metadata(), encoded.payload(), too_small).is_err());
    for limits in [
        RenderAssetPackageLimits {
            max_asset_records: 5,
            ..limits
        },
        RenderAssetPackageLimits {
            max_mip_references: 26,
            ..limits
        },
        RenderAssetPackageLimits {
            max_blob_records: 4,
            ..limits
        },
    ] {
        assert!(encode_render_asset_package(&assets, &options, limits).is_err());
        assert!(
            decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).is_err()
        );
    }
}
