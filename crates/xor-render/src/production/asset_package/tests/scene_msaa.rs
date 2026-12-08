//! 同一版本包仅改变 MSAA 的单字节标签，旧标签保持稳定。
use super::*;

#[test]
fn scene_msaa_package_preserves_existing_tags_and_rejects_unknown_tags() {
    let (assets, options) = fixture::package();
    let limits = RenderAssetPackageLimits::default();
    let baseline = encode_render_asset_package(&assets, &options, limits).unwrap();
    for (tag, mode) in [
        (0, SceneMsaaMode::Disabled),
        (1, SceneMsaaMode::Msaa4x),
        (2, SceneMsaaMode::Msaa4xSampledPbr),
        (3, SceneMsaaMode::Msaa4xSampleShading),
    ] {
        let mut config = options.renderer_config();
        config.scene_msaa = mode;
        let options = RuntimeRenderOptions::new(config).unwrap();
        let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
        let mut expected = baseline.metadata().to_vec();
        expected[228] = tag;
        assert_eq!(encoded.metadata(), expected.as_slice());
        assert_eq!(encoded.payload(), baseline.payload());
        let loaded = decode_render_asset_package(&expected, encoded.payload(), limits).unwrap();
        assert_eq!(loaded.options.renderer_config(), config);
    }
    for invalid in [4, 255] {
        let mut broken = baseline.metadata().to_vec();
        broken[228] = invalid;
        assert!(decode_render_asset_package(&broken, baseline.payload(), limits).is_err());
    }
}
