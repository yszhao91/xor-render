//! 当前包保真配置、共享UV及规范TAA标签；非法模式和截断必须拒绝。
use super::*;

fn version(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[8..12].try_into().unwrap())
}
#[test]
fn current_temporal_preserves_options_uv_aliases_and_rejects_unknown_mode_bytes() {
    let limits = RenderAssetPackageLimits::default();
    let (original_assets, original_options) = fixture::package();
    let old_config = ProductionRendererConfig {
        temporal_aa: TemporalAaMode::Disabled,
        specular_aa: SpecularAaMode::Disabled,
        specular_aa_settings: SpecularAaSettings::default(),
        material_texture_encoding: MaterialTextureEncodingPolicy::Rgba8,
        ..original_options.renderer_config()
    };
    let mut last = None;
    for number in 1..=6 {
        let mut config = old_config;
        let mut assets = original_assets.clone();
        match number {
            2 => config.material_texture_encoding = MaterialTextureEncodingPolicy::PreferBc7,
            3 => {
                config.material_texture_encoding = MaterialTextureEncodingPolicy::PreferBc7;
                let mut texture = super::bc7::fixture::texture();
                texture.mip_provenance = Some(
                    xor_asset::TextureMipProvenance::v1(xor_asset::TextureMipRecipe::Color {
                        alpha: xor_asset::TextureAlphaFilter::Independent,
                    })
                    .unwrap(),
                );
                assets = RenderAssetSnapshot {
                    textures: vec![texture],
                    ..Default::default()
                };
            }
            4 => config.directional_shadow_mode = DirectionalShadowMode::Cascades2,
            5 => config.scene_optional_pipeline_limit = 0,
            6 => {
                assets = fixture::package().0;
                let uv: Arc<[[f32; 2]]> = assets.meshes[0]
                    .vertices
                    .iter()
                    .map(|v| v.uv)
                    .collect::<Vec<_>>()
                    .into();
                for mesh in &mut assets.meshes {
                    mesh.uv1 = Some(uv.clone());
                    for submesh in &mut mesh.submeshes {
                        submesh.uv1_available = true;
                    }
                }
                assets.materials[0].textures.coordinates.base_color =
                    Some(xor_asset::TextureUvTransform {
                        tex_coord: 1,
                        offset: [-0.0, 0.25],
                        ..Default::default()
                    });
            }
            _ => {}
        }
        let options = RuntimeRenderOptions::new(config).unwrap();
        let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
        assert_eq!(
            version(encoded.metadata()),
            crate::production::RENDER_ASSET_PACKAGE_VERSION
        );
        let loaded =
            decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
        assert_eq!(
            loaded.options.renderer_config().temporal_aa,
            TemporalAaMode::Disabled
        );
        assert_eq!(
            loaded.options.renderer_config().specular_aa,
            SpecularAaMode::Disabled
        );
        assert_eq!(
            loaded.options.renderer_config().specular_aa_settings,
            SpecularAaSettings::default()
        );
        let again = encode_render_asset_package(&loaded.assets, &loaded.options, limits).unwrap();
        assert_eq!(again.metadata(), encoded.metadata());
        assert_eq!(again.payload(), encoded.payload());
        last = Some((assets, config, encoded));
    }
    let (assets, mut config, v6) = last.unwrap();
    config.temporal_aa = TemporalAaMode::Taa;
    config.target_budget_bytes = 0;
    config.scene_table_budget_bytes = 0;
    let options = RuntimeRenderOptions::new(config).unwrap();
    let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
    assert_eq!(
        version(encoded.metadata()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    // TAA固定位置保留规范标签；不抬高作者显式零预算。
    assert_eq!(encoded.metadata()[259], 1);
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
    assert_eq!(loaded.options.renderer_config(), config);
    assert_eq!(loaded.options.renderer_config().target_budget_bytes, 0);
    assert_eq!(loaded.options.renderer_config().scene_table_budget_bytes, 0);
    assert_eq!(loaded.assets.materials, assets.materials);
    assert_eq!(
        loaded.assets.meshes[0].submeshes,
        assets.meshes[0].submeshes
    );
    assert!(Arc::ptr_eq(
        loaded.assets.meshes[0].uv1.as_ref().unwrap(),
        loaded.assets.meshes[1].uv1.as_ref().unwrap()
    ));
    assert!(Arc::ptr_eq(
        &loaded.assets.meshes[0].vertices,
        &loaded.assets.meshes[1].vertices
    ));
    assert_eq!(
        &encoded.metadata()[260..],
        &v6.metadata()[260..],
        "TAA切换不得更改UV材质和bank wire"
    );
    assert_eq!(encoded.payload(), v6.payload());
    let again = encode_render_asset_package(&loaded.assets, &loaded.options, limits).unwrap();
    assert_eq!(again.metadata(), encoded.metadata());
    assert_eq!(again.payload(), encoded.payload());
    let empty =
        encode_render_asset_package(&RenderAssetSnapshot::default(), &options, limits).unwrap();
    assert_eq!(empty.metadata().len(), 344);
    config.temporal_aa = TemporalAaMode::TaaSsil;
    let ssil = RuntimeRenderOptions::new(config).unwrap();
    let package = encode_render_asset_package(&assets, &ssil, limits).unwrap();
    assert_eq!(package.metadata()[259], 2);
    assert_eq!(package.payload(), encoded.payload());
    let loaded =
        decode_render_asset_package(package.metadata(), package.payload(), limits).unwrap();
    assert_eq!(loaded.options.renderer_config(), config);
    for tag in [3, 255] {
        let mut broken = encoded.metadata().to_vec();
        broken[259] = tag;
        assert!(decode_render_asset_package(&broken, encoded.payload(), limits).is_err());
    }
    for end in [259, 260] {
        assert!(
            decode_render_asset_package(&encoded.metadata()[..end], encoded.payload(), limits)
                .is_err()
        );
    }
}
