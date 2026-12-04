use super::*;

#[test]
fn texture_footprint_v10_preserves_v9_wire_aliases_and_optional_moments() {
    let limits = RenderAssetPackageLimits::default();
    assert_eq!(SpecularAaMode::default(), SpecularAaMode::Disabled);
    for mode in [
        SpecularAaMode::Disabled,
        SpecularAaMode::Geometric,
        SpecularAaMode::GeometricAndTexture,
        SpecularAaMode::TextureFootprint,
    ] {
        assert_eq!(mode.as_str().parse::<SpecularAaMode>().unwrap(), mode);
    }
    for name in ["textureFootprint", "TextureFootprint ", "Footprint", "3"] {
        assert!(name.parse::<SpecularAaMode>().is_err());
    }
    let (mut assets, original) = super::super::super::fixture::package();
    let (moments, _) = fixture::package();
    assets.textures.extend(moments.textures);
    assets.normal_statistics = moments.normal_statistics;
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
    assets.materials[0].textures.normal = Some("normal-a".into());
    assets.materials[0].surface.normal_scale = -2.0;
    assets.materials[0].textures.coordinates.normal = Some(TextureUvTransform {
        tex_coord: 1,
        offset: [-0.0, 0.25],
        scale: [-2.0, 3.0],
        rotation: 0.5,
    });
    assets.materials[0].textures.samplers.normal =
        Some(TextureSamplerDescriptor::from_codes([1, 2, 0, 4]).unwrap());
    let mut bc7 = super::super::super::bc7::fixture::texture();
    bc7.key = "v10-bc7".into();
    bc7.mip_provenance = Some(
        xor_asset::TextureMipProvenance::v1(xor_asset::TextureMipRecipe::Color {
            alpha: xor_asset::TextureAlphaFilter::Independent,
        })
        .unwrap(),
    );
    let mut alias = bc7.clone();
    alias.key = "v10-bc7-alias".into();
    let compressed_index = assets.textures.len();
    assets.textures.extend([bc7, alias]);
    let config = ProductionRendererConfig {
        temporal_aa: TemporalAaMode::Taa,
        directional_shadow_mode: DirectionalShadowMode::Cascades4,
        scene_optional_pipeline_limit: 79,
        material_texture_encoding: MaterialTextureEncodingPolicy::PreferBc7,
        specular_aa: SpecularAaMode::GeometricAndTexture,
        specular_aa_settings: SpecularAaSettings {
            screen_space_variance: -0.0,
            threshold: 0.4,
        },
        ..original.renderer_config()
    };
    let v9 =
        encode_render_asset_package(&assets, &RuntimeRenderOptions::new(config).unwrap(), limits)
            .unwrap();
    assert_eq!(
        fixture::version(v9.metadata()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let config = ProductionRendererConfig {
        specular_aa: SpecularAaMode::TextureFootprint,
        ..config
    };
    let options = RuntimeRenderOptions::new(config).unwrap();
    let v10 = encode_render_asset_package(&assets, &options, limits).unwrap();
    // 只切换模式字段，配置跨度及所有资产目录保持。
    let mut expected = v9.metadata().to_vec();
    expected[260] = 3;
    assert_eq!(v10.metadata(), expected);
    assert_eq!(v10.payload(), v9.payload());
    assert_eq!(v10.stats(), v9.stats());
    let loaded = decode_render_asset_package(v10.metadata(), v10.payload(), limits).unwrap();
    assert_eq!(loaded.options.renderer_config(), config);
    assert_eq!(
        loaded
            .options
            .renderer_config()
            .specular_aa_settings
            .values()
            .map(f32::to_bits),
        [-0.0f32, 0.4].map(f32::to_bits)
    );
    assert_eq!(loaded.assets.materials, assets.materials);
    assert_eq!(loaded.assets.material_instances, assets.material_instances);
    assert_eq!(
        loaded.assets.meshes[0].submeshes,
        assets.meshes[0].submeshes
    );
    assert_eq!(
        loaded.assets.mesh_lods[0].content_id(),
        assets.mesh_lods[0].content_id()
    );
    assert!(Arc::ptr_eq(
        loaded.assets.meshes[0].uv1.as_ref().unwrap(),
        loaded.assets.meshes[1].uv1.as_ref().unwrap()
    ));
    assert!(Arc::ptr_eq(
        loaded.assets.textures[compressed_index]
            .cooked_bc7
            .as_ref()
            .unwrap(),
        loaded.assets.textures[compressed_index + 1]
            .cooked_bc7
            .as_ref()
            .unwrap()
    ));
    let pairs = &loaded.assets.normal_statistics;
    assert!(Arc::ptr_eq(&pairs[0].chain, &pairs[1].chain));
    assert!(!Arc::ptr_eq(&pairs[0].chain, &pairs[2].chain));
    for (pair, author) in pairs.iter().zip(&assets.normal_statistics) {
        assert_eq!(
            (pair.texture_key.as_str(), pair.texture_revision),
            (author.texture_key.as_str(), author.texture_revision)
        );
        assert_eq!(*pair.chain, *author.chain);
        pair.validate_against_author(loaded.assets.texture(&pair.texture_key).unwrap())
            .unwrap();
    }
    let again = encode_render_asset_package(&loaded.assets, &loaded.options, limits).unwrap();
    assert_eq!(again.metadata(), v10.metadata());
    assert_eq!(again.payload(), v10.payload());
    // 模式不要求统计，仍保作者纹理；目录为空时也必须显式v10。
    assets.normal_statistics.clear();
    let plain = encode_render_asset_package(&assets, &options, limits).unwrap();
    let no_statistics =
        decode_render_asset_package(plain.metadata(), plain.payload(), limits).unwrap();
    assert_eq!(
        fixture::version(plain.metadata()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert!(no_statistics.assets.normal_statistics.is_empty());
    assert_eq!(no_statistics.assets.textures.len(), assets.textures.len());
    for mode in [
        SpecularAaMode::Disabled,
        SpecularAaMode::Geometric,
        SpecularAaMode::GeometricAndTexture,
        SpecularAaMode::TextureFootprint,
    ] {
        let options = RuntimeRenderOptions::new(ProductionRendererConfig {
            // 显式容量64及全部模式均经当前完整合同保真。
            scene_optional_pipeline_limit: 64,
            specular_aa: mode,
            ..Default::default()
        })
        .unwrap();
        let empty =
            encode_render_asset_package(&RenderAssetSnapshot::default(), &options, limits).unwrap();
        assert_eq!(
            fixture::version(empty.metadata()),
            crate::production::RENDER_ASSET_PACKAGE_VERSION
        );
        let restored =
            decode_render_asset_package(empty.metadata(), empty.payload(), limits).unwrap();
        assert_eq!(restored.options.renderer_config().specular_aa, mode);
        if mode == SpecularAaMode::TextureFootprint {
            assert_eq!(empty.metadata().len(), 344);
            assert!(empty.payload().is_empty());
        }
    }
}
