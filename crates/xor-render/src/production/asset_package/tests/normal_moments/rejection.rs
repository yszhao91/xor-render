use super::*;
#[test]
fn normal_moment_v9_rejects_hidden_banks_stale_authors_and_bad_borrowed_proofs() {
    let (assets, options) = fixture::package();
    let limits = RenderAssetPackageLimits::default();
    let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
    let (moment_record, moment_range) = fixture::record(encoded.metadata(), 5);
    for version in 1u32..=8 {
        let mut metadata = encoded.metadata().to_vec();
        metadata[8..12].copy_from_slice(&version.to_le_bytes());
        assert!(decode_render_asset_package(&metadata, encoded.payload(), limits).is_err());
    }
    let mut unknown = encoded.metadata().to_vec();
    unknown[moment_record] = 6;
    assert!(decode_render_asset_package(&unknown, encoded.payload(), limits).is_err());
    let mut corrupted = encoded.payload().to_vec();
    corrupted[moment_range.start + 19] = 128; // 已知codec来源flags位置；未知位不能降级。
    let mut metadata = encoded.metadata().to_vec();
    fixture::refresh(
        &mut metadata,
        &corrupted,
        moment_record,
        moment_range.clone(),
    );
    assert!(decode_render_asset_package(&metadata, &corrupted, limits).is_err());
    let (raw_record, raw_range) = fixture::record(encoded.metadata(), 3);
    let mut author = encoded.payload().to_vec();
    author[raw_range.start] ^= 1;
    let mut metadata = encoded.metadata().to_vec();
    fixture::refresh(&mut metadata, &author, raw_record, raw_range);
    assert!(
        decode_render_asset_package(&metadata, &author, limits).is_err(),
        "外层和bank摘要都通过仍须拒绝统计作者失配"
    );
    let directory = fixture::directory_start(encoded.metadata());
    let mut stale = encoded.metadata().to_vec();
    stale[directory + 16..directory + 24].copy_from_slice(&38u64.to_le_bytes());
    assert!(decode_render_asset_package(&stale, encoded.payload(), limits).is_err());
    let mut duplicate = encoded.metadata().to_vec();
    duplicate[directory + 32..directory + 40].copy_from_slice(b"normal-a");
    assert!(decode_render_asset_package(&duplicate, encoded.payload(), limits).is_err());
    let mut dangling = encoded.metadata().to_vec();
    dangling[directory + 8..directory + 16].copy_from_slice(b"missing!");
    assert!(decode_render_asset_package(&dangling, encoded.payload(), limits).is_err());
    let mut wrong_type = encoded.metadata().to_vec();
    wrong_type[directory + 24..directory + 28].copy_from_slice(&0u32.to_le_bytes());
    assert!(decode_render_asset_package(&wrong_type, encoded.payload(), limits).is_err());
    let mut hidden = encoded.metadata().to_vec();
    hidden[directory..directory + 4].copy_from_slice(&0u32.to_le_bytes());
    hidden.truncate(directory + 4);
    assert!(
        decode_render_asset_package(&hidden, encoded.payload(), limits).is_err(),
        "未引用kind5不能偷渡"
    );
    for end in [directory, encoded.metadata().len() - 1] {
        assert!(
            decode_render_asset_package(&encoded.metadata()[..end], encoded.payload(), limits)
                .is_err()
        );
    }
    let mut duplicate = assets.clone();
    duplicate.normal_statistics[1].texture_key = "normal-a".into();
    assert!(encode_render_asset_package(&duplicate, &options, limits).is_err());
    let mut stale = assets.clone();
    stale.normal_statistics[0].texture_revision += 1;
    assert!(encode_render_asset_package(&stale, &options, limits).is_err());
    let mut dangling = assets;
    dangling.normal_statistics[0].texture_key = "missing".into();
    assert!(encode_render_asset_package(&dangling, &options, limits).is_err());
}
