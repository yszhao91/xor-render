//! v8真包继承UV/sampler/provenance/BC7和TAA；独立9B原bits，不复刻被测codec。
use super::*;

#[test]
fn specular_v8_extends_v7_by_nine_bytes_preserving_aliases_and_dormant_presets() {
    let (mut assets, options) = fixture::package();
    let limits = RenderAssetPackageLimits::default();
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
    assets.materials[0].textures.coordinates.base_color = Some(TextureUvTransform {
        tex_coord: 1,
        offset: [-0.0, 0.25],
        ..Default::default()
    });
    assets.materials[0].textures.samplers.base_color =
        Some(TextureSamplerDescriptor::from_codes([1, 2, 0, 4]).unwrap());
    let mut compressed = super::bc7::fixture::texture();
    compressed.key = "v8-bc7".into();
    compressed.mip_provenance = Some(
        xor_asset::TextureMipProvenance::v1(xor_asset::TextureMipRecipe::Color {
            alpha: xor_asset::TextureAlphaFilter::Independent,
        })
        .unwrap(),
    );
    let mut alias = compressed.clone();
    alias.key = "v8-bc7-alias".into();
    let texture_index = assets.textures.len();
    assets.textures.extend([compressed, alias]);
    let config = ProductionRendererConfig {
        temporal_aa: TemporalAaMode::Taa,
        material_texture_encoding: MaterialTextureEncodingPolicy::PreferBc7,
        target_budget_bytes: 0,
        scene_table_budget_bytes: 0,
        ..options.renderer_config()
    };
    let v7 =
        encode_render_asset_package(&assets, &RuntimeRenderOptions::new(config).unwrap(), limits)
            .unwrap();
    assert_eq!(
        u32::from_le_bytes(v7.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    for (mode, values) in [
        (SpecularAaMode::Geometric, [0.15, 0.2]),
        (SpecularAaMode::Disabled, [0.125, 0.4]),
        (SpecularAaMode::Disabled, [-0.0, -0.0]),
        (SpecularAaMode::Geometric, [0.25, 1.0]),
    ] {
        let settings = SpecularAaSettings {
            screen_space_variance: values[0],
            threshold: values[1],
        };
        let config = ProductionRendererConfig {
            specular_aa: mode,
            specular_aa_settings: settings,
            ..config
        };
        let options = RuntimeRenderOptions::new(config).unwrap();
        let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
        assert_eq!(
            u32::from_le_bytes(encoded.metadata()[8..12].try_into().unwrap()),
            crate::production::RENDER_ASSET_PACKAGE_VERSION
        );
        assert_eq!(&encoded.metadata()[80..260], &v7.metadata()[80..260]);
        let mut expected = vec![u8::from(mode == SpecularAaMode::Geometric)];
        for value in values {
            expected.extend(value.to_bits().to_le_bytes());
        }
        assert_eq!(&encoded.metadata()[260..269], expected.as_slice());
        assert_eq!(&encoded.metadata()[269..], &v7.metadata()[269..]);
        assert_eq!(encoded.payload(), v7.payload());
        let loaded =
            decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
        assert_eq!(loaded.options.renderer_config(), config);
        assert_eq!(
            loaded
                .options
                .renderer_config()
                .specular_aa_settings
                .values()
                .map(f32::to_bits),
            values.map(f32::to_bits)
        );
        assert_eq!(loaded.assets.materials, assets.materials);
        assert_eq!(loaded.assets.material_instances, assets.material_instances);
        assert_eq!(
            loaded.assets.meshes[0].submeshes,
            assets.meshes[0].submeshes
        );
        assert_eq!(
            loaded.assets.textures[texture_index].mip_provenance,
            assets.textures[texture_index].mip_provenance
        );
        assert!(Arc::ptr_eq(
            loaded.assets.textures[texture_index]
                .cooked_bc7
                .as_ref()
                .unwrap(),
            loaded.assets.textures[texture_index + 1]
                .cooked_bc7
                .as_ref()
                .unwrap()
        ));
        assert!(Arc::ptr_eq(
            loaded.assets.meshes[0].uv1.as_ref().unwrap(),
            loaded.assets.meshes[1].uv1.as_ref().unwrap()
        ));
        let again = encode_render_asset_package(&loaded.assets, &loaded.options, limits).unwrap();
        assert_eq!(again.metadata(), encoded.metadata());
        assert_eq!(again.payload(), encoded.payload());
        let empty =
            encode_render_asset_package(&RenderAssetSnapshot::default(), &options, limits).unwrap();
        assert_eq!(empty.metadata().len(), 344);
    }
}

#[test]
fn specular_v8_rejects_unknown_tags_invalid_numbers_and_truncation_without_old_wire_changes() {
    let limits = RenderAssetPackageLimits::default();
    let config = ProductionRendererConfig {
        specular_aa_settings: SpecularAaSettings {
            screen_space_variance: 0.125,
            threshold: 0.4,
        },
        ..Default::default()
    };
    let options = RuntimeRenderOptions::new(config).unwrap();
    let encoded =
        encode_render_asset_package(&RenderAssetSnapshot::default(), &options, limits).unwrap();
    assert_eq!(encoded.metadata().len(), 344);
    assert_eq!(encoded.metadata()[260], 0, "关闭但非默认预设仍升级并保真");
    for tag in [4, 255] {
        let mut broken = encoded.metadata().to_vec();
        broken[260] = tag;
        assert!(decode_render_asset_package(&broken, encoded.payload(), limits).is_err());
    }
    for (offset, invalid) in [
        (261, f32::NAN),
        (261, f32::INFINITY),
        (261, -0.01),
        (261, 0.251),
        (265, f32::NAN),
        (265, f32::NEG_INFINITY),
        (265, -0.01),
        (265, 1.001),
    ] {
        let mut broken = encoded.metadata().to_vec();
        broken[offset..offset + 4].copy_from_slice(&invalid.to_bits().to_le_bytes());
        assert!(decode_render_asset_package(&broken, encoded.payload(), limits).is_err());
    }
    for end in [260, 261, 264, 265, 268] {
        assert!(
            decode_render_asset_package(&encoded.metadata()[..end], encoded.payload(), limits)
                .is_err()
        );
    }
    let mut unsupported = encoded.metadata().to_vec();
    unsupported[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(
        decode_render_asset_package(&unsupported, encoded.payload(), limits),
        Err(RenderAssetPackageError::UnsupportedVersion(u32::MAX))
    ));
}
