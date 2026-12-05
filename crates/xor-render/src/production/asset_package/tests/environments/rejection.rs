use super::*;

#[test]
fn hdr_v11_rejects_old_versions_bad_proofs_and_joint_cold_budget_overflow() {
    let limits = RenderAssetPackageLimits::default();
    let (assets, options) = fixture::package();
    let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
    let exact = RenderAssetPackageLimits {
        max_decoded_payload_bytes: loaded.stats.decoded_unique_payload_bytes,
        ..limits
    };
    assert!(decode_render_asset_package(encoded.metadata(), encoded.payload(), exact).is_ok());
    let short = RenderAssetPackageLimits {
        max_decoded_payload_bytes: exact.max_decoded_payload_bytes - 1,
        ..limits
    };
    assert!(matches!(
        decode_render_asset_package(encoded.metadata(), encoded.payload(), short),
        Err(RenderAssetPackageError::LimitExceeded {
            field: "解码独占载荷字节",
            ..
        })
    ));
    let encoded_short = RenderAssetPackageLimits {
        max_decoded_payload_bytes: encoded.stats().decoded_unique_payload_bytes - 1,
        ..limits
    };
    assert!(encode_render_asset_package(&assets, &options, encoded_short).is_err());
    for version in [9u32, 10] {
        let mut metadata = encoded.metadata().to_vec();
        metadata[8..12].copy_from_slice(&version.to_le_bytes());
        assert!(matches!(
            decode_render_asset_package(&metadata, encoded.payload(), limits),
            Err(RenderAssetPackageError::UnsupportedVersion(v)) if v == version
        ));
    }
    let (bank, range) = fixture::record(encoded.metadata(), 6);
    let mut metadata = encoded.metadata().to_vec();
    metadata[bank] = 7;
    assert!(decode_render_asset_package(&metadata, encoded.payload(), limits).is_err());
    let mut payload = encoded.payload().to_vec();
    payload[range.end - 16] ^= 1;
    let mut metadata = encoded.metadata().to_vec();
    fixture::refresh(&mut metadata, &payload, bank, range.clone());
    assert!(
        decode_render_asset_package(&metadata, &payload, limits).is_err(),
        "外层银行与payload摘要重签不能替代环境codec内摘要"
    );
    let mut payload = encoded.payload().to_vec();
    payload[range.start + 8..range.start + 12].copy_from_slice(&2u32.to_le_bytes());
    let mut metadata = encoded.metadata().to_vec();
    fixture::refresh(&mut metadata, &payload, bank, range.clone());
    assert!(decode_render_asset_package(&metadata, &payload, limits).is_err());
    let directory = fixture::directory_start(encoded.metadata(), &assets);
    let first = &assets.environments[0];
    let namespace = directory + 8;
    let key = namespace + first.namespace().len() + 4;
    let revision = key + first.key().len();
    let content = revision + 8;
    let reference = content + 32;
    let mut metadata = encoded.metadata().to_vec();
    metadata[content] ^= 1;
    assert!(
        decode_render_asset_package(&metadata, encoded.payload(), limits).is_err(),
        "旧content proof必须在typed source前拒绝"
    );
    let mut metadata = encoded.metadata().to_vec();
    metadata[reference..reference + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(decode_render_asset_package(&metadata, encoded.payload(), limits).is_err());
    let mut metadata = encoded.metadata().to_vec();
    metadata[namespace..namespace + first.namespace().len()].fill(b' ');
    assert!(decode_render_asset_package(&metadata, encoded.payload(), limits).is_err());
    let mut duplicate = assets.clone();
    duplicate
        .environments
        .push(duplicate.environments[0].clone());
    assert!(
        encode_render_asset_package(&duplicate, &options, limits).is_err(),
        "同内容/revision的重复namespace/key也不能成功"
    );
    let mut mismatch = assets.clone();
    mismatch.environments[1] = mismatch.environments[1]
        .with_identity("world", "hdr", 73)
        .unwrap();
    assert!(encode_render_asset_package(&mismatch, &options, limits).is_err());
    let mut metadata = encoded.metadata().to_vec();
    metadata[directory..directory + 4].copy_from_slice(&0u32.to_le_bytes());
    metadata.truncate(directory + 4);
    assert!(
        decode_render_asset_package(&metadata, encoded.payload(), limits).is_err(),
        "kind6不能存在未引用bank"
    );
    let mut metadata = encoded.metadata().to_vec();
    metadata[directory..directory + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(decode_render_asset_package(&metadata, encoded.payload(), limits).is_err());
    for end in [269, directory, encoded.metadata().len() - 1] {
        assert!(
            decode_render_asset_package(&encoded.metadata()[..end], encoded.payload(), limits)
                .is_err()
        );
    }
    let mut metadata = encoded.metadata().to_vec();
    metadata.push(0);
    assert!(decode_render_asset_package(&metadata, encoded.payload(), limits).is_err());
    for limited in [
        RenderAssetPackageLimits {
            max_payload_bytes: encoded.payload().len() as u64 - 1,
            ..limits
        },
        RenderAssetPackageLimits {
            max_metadata_bytes: encoded.metadata().len() as u64 - 1,
            ..limits
        },
        RenderAssetPackageLimits {
            max_asset_records: 13,
            ..limits
        },
        RenderAssetPackageLimits {
            max_total_string_bytes: 1,
            ..limits
        },
    ] {
        assert!(encode_render_asset_package(&assets, &options, limited).is_err());
        assert!(
            decode_render_asset_package(encoded.metadata(), encoded.payload(), limited).is_err()
        );
    }
    let mut metadata = encoded.metadata().to_vec();
    metadata[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(
        decode_render_asset_package(&metadata, encoded.payload(), limits),
        Err(RenderAssetPackageError::UnsupportedVersion(u32::MAX))
    ));
}
