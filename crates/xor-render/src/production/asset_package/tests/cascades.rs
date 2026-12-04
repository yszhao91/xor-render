//! 手写级联字段字节作为独立oracle，并验证当前完整配置及共享资源。
use super::{bc7::fixture as bc7_fixture, *};
use xor_asset::{TextureAlphaFilter, TextureMipProvenance, TextureMipRecipe};

fn version(metadata: &[u8]) -> u32 {
    u32::from_le_bytes(metadata[8..12].try_into().unwrap())
}

#[test]
fn current_cascades_preserve_dormant_bits_provenance_and_shared_banks() {
    let limits = RenderAssetPackageLimits::default();
    let config = ProductionRendererConfig {
        material_texture_encoding: MaterialTextureEncodingPolicy::PreferBc7,
        ..Default::default()
    };
    let options = RuntimeRenderOptions::new(config).unwrap();
    let mut texture = bc7_fixture::texture();
    let mut assets = RenderAssetSnapshot {
        textures: vec![texture.clone()],
        ..Default::default()
    };
    let v2 = encode_render_asset_package(&assets, &options, limits).unwrap();
    assert_eq!(
        version(v2.metadata()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let old_options = v2.metadata()[80..230].to_vec();
    texture.mip_provenance = Some(
        TextureMipProvenance::v1(TextureMipRecipe::Color {
            alpha: TextureAlphaFilter::Independent,
        })
        .unwrap(),
    );
    let mut alias = texture.clone();
    alias.key = "alias".into();
    assets.textures = vec![texture, alias];
    let v3 = encode_render_asset_package(&assets, &options, limits).unwrap();
    assert_eq!(
        version(v3.metadata()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert_eq!(&v3.metadata()[80..230], old_options);
    let loaded_v3 = decode_render_asset_package(v3.metadata(), v3.payload(), limits).unwrap();
    assert_eq!(
        loaded_v3.options.renderer_config().directional_shadow_mode,
        DirectionalShadowMode::Single
    );
    assert_eq!(
        loaded_v3.options.renderer_config().shadow_cascades,
        ShadowCascadeSettings::default()
    );
    let restored_v3 =
        encode_render_asset_package(&loaded_v3.assets, &loaded_v3.options, limits).unwrap();
    assert_eq!(restored_v3.metadata(), v3.metadata());
    assert_eq!(restored_v3.payload(), v3.payload());

    let preset = ShadowCascadeSettings {
        max_distance: 101.0,
        split_lambda: 0.25,
        blend_fraction: 0.2,
        fade_fraction: -0.0,
        normal_bias_texels: 3.0,
        receiver_bias_texels: 2.0,
    };
    let values: [f32; 6] = [101.0, 0.25, 0.2, -0.0, 3.0, 2.0];
    for (mode, tag) in [
        (DirectionalShadowMode::Single, 0),
        (DirectionalShadowMode::Cascades2, 1),
        (DirectionalShadowMode::Cascades4, 2),
    ] {
        let requested = RuntimeRenderOptions::new(ProductionRendererConfig {
            directional_shadow_mode: mode,
            shadow_cascades: preset,
            ..config
        })
        .unwrap();
        let encoded = encode_render_asset_package(&assets, &requested, limits).unwrap();
        assert_eq!(
            version(encoded.metadata()),
            crate::production::RENDER_ASSET_PACKAGE_VERSION
        );
        assert_eq!(&encoded.metadata()[80..230], old_options);
        let mut extension = vec![tag];
        for value in values {
            extension.extend_from_slice(&value.to_bits().to_le_bytes());
        }
        assert_eq!(&encoded.metadata()[230..255], extension);
        // 只切换级联预设，完整来源标签和bank必须保持。
        assert_eq!(&encoded.metadata()[255..], &v3.metadata()[255..]);
        assert_eq!(encoded.payload(), v3.payload());
        let loaded =
            decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
        assert_eq!(
            loaded.options.renderer_config().directional_shadow_mode,
            mode
        );
        assert_eq!(
            loaded
                .options
                .renderer_config()
                .shadow_cascades
                .values()
                .map(f32::to_bits),
            values.map(f32::to_bits)
        );
        assert_eq!(loaded.stats, encoded.stats());
        assert_eq!(loaded.stats.decoded_unique_payload_bytes, 340 + 112);
        let textures = &loaded.assets.textures;
        assert_eq!(
            textures[0].mip_provenance,
            assets.textures[0].mip_provenance
        );
        assert!(Arc::ptr_eq(
            textures[0].cooked_bc7.as_ref().unwrap(),
            textures[1].cooked_bc7.as_ref().unwrap()
        ));
        for mip in 0..4 {
            assert!(Arc::ptr_eq(
                &textures[0].mips[mip].rgba8,
                &textures[1].mips[mip].rgba8
            ));
            assert_eq!(
                textures[0].mips[mip].rgba8,
                assets.textures[0].mips[mip].rgba8
            );
        }
        let again = encode_render_asset_package(&loaded.assets, &loaded.options, limits).unwrap();
        assert_eq!(again.metadata(), encoded.metadata());
        assert_eq!(again.payload(), encoded.payload());

        let mut bad_mode = encoded.metadata().to_vec();
        bad_mode[230] = 3;
        assert!(decode_render_asset_package(&bad_mode, encoded.payload(), limits).is_err());
        for (offset, bits) in [(231, 0u32), (235, f32::NAN.to_bits())] {
            let mut broken = encoded.metadata().to_vec();
            broken[offset..offset + 4].copy_from_slice(&bits.to_le_bytes());
            assert!(decode_render_asset_package(&broken, encoded.payload(), limits).is_err());
        }
        for end in [230, 231, 254] {
            assert!(
                decode_render_asset_package(&encoded.metadata()[..end], encoded.payload(), limits)
                    .is_err()
            );
        }
    }
    // 空资源也须保留当前完整配置，包括Disabled时休眠的Single预设。
    let options = RuntimeRenderOptions::new(ProductionRendererConfig {
        scene_optional_pipeline_limit: 64,
        shadow_quality: ShadowQuality::Disabled,
        shadow_cascades: preset,
        ..Default::default()
    })
    .unwrap();
    let empty =
        encode_render_asset_package(&RenderAssetSnapshot::default(), &options, limits).unwrap();
    assert_eq!(empty.metadata().len(), 344);
    let loaded = decode_render_asset_package(empty.metadata(), empty.payload(), limits).unwrap();
    assert_eq!(
        loaded
            .options
            .renderer_config()
            .shadow_cascades
            .values()
            .map(f32::to_bits),
        values.map(f32::to_bits)
    );
}
