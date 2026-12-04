//! 原真包携带AO/已有目录开关，严格冷门与旧byte不被新能力改写。
use super::*;
#[test]
fn e81_screen_ao_v17_original_banks_options_and_invalid_metadata_are_strict() {
    let (assets, options) = fixture::package();
    let old = encode_render_asset_package(&assets, &options, Default::default()).unwrap();
    assert_eq!(
        u32::from_le_bytes(old.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let settings = ScreenAoSettings {
        radius: 0.613975,
        intensity: 1.432157,
        bias: 0.027134,
    };
    let base = options.renderer_config();
    for (mode, directory) in [
        (ScreenAoMode::Disabled, false),
        (ScreenAoMode::Ssao, false),
        (ScreenAoMode::Ssao, true),
    ] {
        let config = ProductionRendererConfig {
            screen_ao: mode,
            screen_ao_settings: settings,
            gpu_local_light_directory: directory,
            ..base
        };
        let options = RuntimeRenderOptions::new(config).unwrap();
        let encoded = encode_render_asset_package(&assets, &options, Default::default()).unwrap();
        let loaded =
            decode_render_asset_package(encoded.metadata(), encoded.payload(), Default::default())
                .unwrap();
        assert_eq!(
            loaded.package_version,
            crate::production::RENDER_ASSET_PACKAGE_VERSION
        );
        assert_eq!(loaded.options, options);
        assert_eq!(loaded.options.renderer_config().target_budget_bytes, 29);
        assert_eq!(
            loaded.stats.decoded_unique_payload_bytes,
            decode_render_asset_package(old.metadata(), old.payload(), Default::default())
                .unwrap()
                .stats
                .decoded_unique_payload_bytes
        );
        let again =
            encode_render_asset_package(&loaded.assets, &loaded.options, Default::default())
                .unwrap();
        assert_eq!(again.metadata(), encoded.metadata());
        assert_eq!(again.payload(), encoded.payload());
        let marker = settings.radius.to_le_bytes();
        let offsets = encoded
            .metadata()
            .windows(4)
            .enumerate()
            .filter_map(|(i, v)| (v == marker).then_some(i))
            .collect::<Vec<_>>();
        assert_eq!(offsets.len(), 1);
        let start = offsets[0];
        for (at, bytes) in [
            (start, f32::NAN.to_le_bytes()),
            (start + 4, (-1_f32).to_le_bytes()),
            (start + 8, (2_f32).to_le_bytes()),
        ] {
            let mut forged = encoded.metadata().to_vec();
            forged[at..at + 4].copy_from_slice(&bytes);
            assert!(
                decode_render_asset_package(&forged, encoded.payload(), Default::default())
                    .is_err()
            );
        }
        let mut forged = encoded.metadata().to_vec();
        forged[start - 1] = 2;
        assert!(
            decode_render_asset_package(&forged, encoded.payload(), Default::default()).is_err()
        );
        forged = encoded.metadata().to_vec();
        forged[start + 12] = 2;
        assert!(
            decode_render_asset_package(&forged, encoded.payload(), Default::default()).is_err()
        );
    }
    let loaded =
        decode_render_asset_package(old.metadata(), old.payload(), Default::default()).unwrap();
    assert_eq!(
        loaded.options.renderer_config().screen_ao,
        ScreenAoMode::Disabled
    );
    assert_eq!(
        loaded.options.renderer_config().screen_ao_settings,
        ScreenAoSettings::default()
    );
    let again =
        encode_render_asset_package(&loaded.assets, &loaded.options, Default::default()).unwrap();
    assert_eq!(again.metadata(), old.metadata());
    assert_eq!(again.payload(), old.payload());
    for settings in [
        ScreenAoSettings {
            radius: 0.,
            ..settings
        },
        ScreenAoSettings {
            intensity: 4.0001,
            ..settings
        },
        ScreenAoSettings {
            bias: -0.1,
            ..settings
        },
    ] {
        assert!(
            RuntimeRenderOptions::new(ProductionRendererConfig {
                screen_ao_settings: settings,
                ..base
            })
            .is_err()
        );
    }
}
