//! V19真实原bank/Auto与休眠预设；默认旧bytes稳定且错误不吞作者值。
use super::*;
#[test]
fn e83_auto_texture_streaming_v19_preserves_original_banks_and_valid_low_hard_budget() {
    let (assets, options) = fixture::package();
    let old = encode_render_asset_package(&assets, &options, Default::default()).unwrap();
    assert_eq!(
        u32::from_le_bytes(old.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let settings = MaterialTextureStreamingSettings {
        soft_budget_bytes: 1_000_003,
        max_upload_bytes_per_frame: 65_537,
        texels_per_pixel: 1.375,
        downshift_delay_frames: 17,
    };
    for policy in [
        MaterialTextureResidencyPolicy::Auto,
        MaterialTextureResidencyPolicy::Full,
        MaterialTextureResidencyPolicy::MaxDimension(2),
    ] {
        let config = ProductionRendererConfig {
            material_texture_residency: policy,
            material_texture_streaming: settings,
            resident_texture_budget_bytes: 2_000_007,
            upload_staging_budget_bytes: 123_456,
            ..options.renderer_config()
        };
        let requested = RuntimeRenderOptions::new(config).unwrap();
        let encoded = encode_render_asset_package(&assets, &requested, Default::default()).unwrap();
        let loaded =
            decode_render_asset_package(encoded.metadata(), encoded.payload(), Default::default())
                .unwrap();
        assert_eq!(
            loaded.package_version,
            crate::production::RENDER_ASSET_PACKAGE_VERSION
        );
        assert_eq!(loaded.options, requested);
        assert_eq!(
            encoded.payload(),
            old.payload(),
            "驻留策略不能删完整作者bank"
        );
        let again =
            encode_render_asset_package(&loaded.assets, &loaded.options, Default::default())
                .unwrap();
        assert_eq!(again.metadata(), encoded.metadata());
        assert_eq!(again.payload(), encoded.payload());
        let marker = settings.texels_per_pixel.to_le_bytes();
        let offsets = encoded
            .metadata()
            .windows(4)
            .enumerate()
            .filter_map(|(i, w)| (w == marker).then_some(i))
            .collect::<Vec<_>>();
        assert_eq!(offsets.len(), 1);
        let mut forged = encoded.metadata().to_vec();
        forged[offsets[0]..offsets[0] + 4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(
            decode_render_asset_package(&forged, encoded.payload(), Default::default()).is_err()
        );
        if policy == MaterialTextureResidencyPolicy::Auto {
            let mut forged = encoded.metadata().to_vec();
            forged[8..12].copy_from_slice(&18_u32.to_le_bytes());
            assert!(
                decode_render_asset_package(&forged, encoded.payload(), Default::default())
                    .is_err()
            );
        }
    }
    let loaded =
        decode_render_asset_package(old.metadata(), old.payload(), Default::default()).unwrap();
    assert_eq!(
        loaded.options.renderer_config().material_texture_streaming,
        MaterialTextureStreamingSettings::default()
    );
    let again =
        encode_render_asset_package(&loaded.assets, &loaded.options, Default::default()).unwrap();
    assert_eq!(again.metadata(), old.metadata());
    assert_eq!(again.payload(), old.payload());
}
