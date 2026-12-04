//! 新首用模式只扩原配置尾；全部已有资产银行不改字节。
use super::*;
#[test]
fn e89_first_use_v22_v23_preserve_asset_banks_and_reject_dormant_invalid_settings() {
    let (assets, options) = fixture::package();
    let original = encode_render_asset_package(&assets, &options, Default::default()).unwrap();
    for (view, mode, settings, _version) in [
        (
            DebugViewMode::WorldNormal,
            SpatialMaintenanceMode::RefitOnly,
            SpatialMaintenanceSettings::default(),
            22,
        ),
        (
            DebugViewMode::IndirectAo,
            SpatialMaintenanceMode::Incremental,
            SpatialMaintenanceSettings {
                work_items_per_frame: 1024,
                changed_sources_before_rebuild: 31,
                root_area_growth: 1.375,
                cpu_coarse_culling: false,
            },
            23,
        ),
        (
            DebugViewMode::Lit,
            SpatialMaintenanceMode::RefitOnly,
            SpatialMaintenanceSettings {
                changed_sources_before_rebuild: 1,
                ..Default::default()
            },
            23,
        ),
    ] {
        let mut config = options.renderer_config();
        config.debug_view = view;
        config.spatial_maintenance = mode;
        config.spatial_maintenance_settings = settings;
        let requested = RuntimeRenderOptions::new(config).unwrap();
        let encoded = encode_render_asset_package(&assets, &requested, Default::default()).unwrap();
        assert_eq!(encoded.payload(), original.payload());
        let loaded =
            decode_render_asset_package(encoded.metadata(), encoded.payload(), Default::default())
                .unwrap();
        assert_eq!(
            loaded.package_version,
            crate::production::RENDER_ASSET_PACKAGE_VERSION
        );
        assert_eq!(loaded.options, requested);
        let again =
            encode_render_asset_package(&loaded.assets, &loaded.options, Default::default())
                .unwrap();
        assert_eq!(again.metadata(), encoded.metadata());
        assert_eq!(again.payload(), encoded.payload());
    }
    for settings in [
        SpatialMaintenanceSettings {
            work_items_per_frame: 511,
            ..Default::default()
        },
        SpatialMaintenanceSettings {
            changed_sources_before_rebuild: 0,
            ..Default::default()
        },
        SpatialMaintenanceSettings {
            root_area_growth: f32::NAN,
            ..Default::default()
        },
        SpatialMaintenanceSettings {
            root_area_growth: 1.0,
            ..Default::default()
        },
    ] {
        let mut config = options.renderer_config();
        config.spatial_maintenance_settings = settings;
        assert_eq!(
            config.spatial_maintenance,
            SpatialMaintenanceMode::RefitOnly
        );
        assert_eq!(
            RuntimeRenderOptions::new(config).unwrap_err().field,
            "spatial_maintenance_settings"
        );
    }
}
