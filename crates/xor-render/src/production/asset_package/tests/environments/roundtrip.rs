use super::*;

#[test]
fn hdr_v11_roundtrip_preserves_source_owners_metadata_and_all_prior_modes() {
    let limits = RenderAssetPackageLimits::default();
    let (assets, original) = fixture::package();
    for mode in [
        SpecularAaMode::Disabled,
        SpecularAaMode::Geometric,
        SpecularAaMode::GeometricAndTexture,
        SpecularAaMode::TextureFootprint,
    ] {
        let config = ProductionRendererConfig {
            gpu_environment_ibl: true,
            environment_budget_bytes: 32 * 1024 * 1024,
            environment_max_evaluations: 71,
            environment_update_policy: EnvironmentUpdatePolicy::Bounded,
            specular_aa: mode,
            temporal_aa: TemporalAaMode::Taa,
            directional_shadow_mode: DirectionalShadowMode::Cascades4,
            scene_optional_pipeline_limit: 83,
            material_texture_encoding: MaterialTextureEncodingPolicy::PreferBc7,
            ..original.renderer_config()
        };
        let options = RuntimeRenderOptions::new(config).unwrap();
        let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
        assert_eq!(
            fixture::version(encoded.metadata()),
            crate::production::RENDER_ASSET_PACKAGE_VERSION
        );
        let loaded =
            decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
        assert_eq!(loaded.options.renderer_config(), config);
        assert_eq!(loaded.stats.environment_count, 4);
        assert_eq!(loaded.stats.environment_bank_count, 3);
        assert_eq!(
            loaded.stats.decoded_unique_payload_bytes,
            encoded.stats().decoded_unique_payload_bytes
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
        assert_eq!(
            *loaded.assets.normal_statistics[0].chain,
            *assets.normal_statistics[0].chain
        );
        assert_eq!(
            loaded
                .assets
                .textures
                .last()
                .unwrap()
                .cooked_bc7
                .as_ref()
                .unwrap()
                .mips,
            assets
                .textures
                .last()
                .unwrap()
                .cooked_bc7
                .as_ref()
                .unwrap()
                .mips
        );
        for (actual, author) in loaded.assets.environments.iter().zip(&assets.environments) {
            assert_eq!(
                (
                    actual.asset_key(),
                    actual.revision(),
                    actual.width(),
                    actual.height(),
                    actual.content_id()
                ),
                (
                    author.asset_key(),
                    author.revision(),
                    author.width(),
                    author.height(),
                    author.content_id()
                )
            );
            assert_eq!(
                actual
                    .rgba32f()
                    .iter()
                    .map(|p| p.map(f32::to_bits))
                    .collect::<Vec<_>>(),
                author
                    .rgba32f()
                    .iter()
                    .map(|p| p.map(f32::to_bits))
                    .collect::<Vec<_>>()
            );
            assert_eq!(actual.rgba16f_le(), author.rgba16f_le());
            assert_eq!(actual.quantization(), author.quantization());
            assert_eq!(
                actual.metadata().colorimetry(),
                author.metadata().colorimetry()
            );
            assert_eq!(
                actual.metadata().radiance_unit(),
                author.metadata().radiance_unit()
            );
            assert_eq!(
                actual.metadata().exposure_encoded(),
                author.metadata().exposure_encoded()
            );
            assert_eq!(
                actual
                    .metadata()
                    .exposure_values()
                    .iter()
                    .map(|v| v.to_bits())
                    .collect::<Vec<_>>(),
                author
                    .metadata()
                    .exposure_values()
                    .iter()
                    .map(|v| v.to_bits())
                    .collect::<Vec<_>>()
            );
            assert_eq!(
                actual.metadata().exposure_product().to_bits(),
                author.metadata().exposure_product().to_bits()
            );
            assert_eq!(
                actual
                    .metadata()
                    .declared_primaries()
                    .map(|p| p.map(f64::to_bits)),
                author
                    .metadata()
                    .declared_primaries()
                    .map(|p| p.map(f64::to_bits))
            );
        }
        let environments = &loaded.assets.environments;
        assert_eq!(
            environments[0].source_owner_identity(),
            environments[1].source_owner_identity()
        );
        assert_eq!(
            environments[0].rgba16f_le().as_ptr(),
            environments[1].rgba16f_le().as_ptr()
        );
        assert_eq!(
            environments[0].metadata() as *const _,
            environments[1].metadata() as *const _
        );
        assert_ne!(
            environments[0].source_owner_identity(),
            environments[2].source_owner_identity()
        );
        assert_ne!(
            environments[0].rgba16f_le().as_ptr(),
            environments[2].rgba16f_le().as_ptr()
        );
        assert_eq!(
            environments[3].rgba32f()[0][0].to_bits(),
            (-0.0f32).to_bits()
        );
        assert_eq!(&environments[3].rgba16f_le()[..2], &0x8000u16.to_le_bytes());
        let again = encode_render_asset_package(&loaded.assets, &loaded.options, limits).unwrap();
        assert_eq!(again.metadata(), encoded.metadata());
        assert_eq!(again.payload(), encoded.payload());
        let mut no_environment = assets.clone();
        no_environment.environments.clear();
        let prior = encode_render_asset_package(&no_environment, &options, limits).unwrap();
        assert_eq!(
            fixture::version(prior.metadata()),
            crate::production::RENDER_ASSET_PACKAGE_VERSION
        );
        let baseline =
            decode_render_asset_package(prior.metadata(), prior.payload(), limits).unwrap();
        let actual_environment_bytes = [0usize, 2, 3]
            .into_iter()
            .map(|i| {
                let source = &environments[i];
                source.rgba32f().len() as u64 * 24
                    + source.metadata().dynamic_capacity_bytes().unwrap()
            })
            .sum::<u64>();
        assert_eq!(
            loaded.stats.decoded_unique_payload_bytes - baseline.stats.decoded_unique_payload_bytes,
            actual_environment_bytes
        );
    }
    // HOST受管原身份只能clone；不能用旧费用保留更长新key或新revision。
    use crate::production::environment_preparation::memory::HostMemory;
    let mut managed = RenderEnvironmentAsset::from_payload(
        "world",
        "hdr",
        73,
        xor_asset::EnvironmentPayload::from_rgba32f(
            2,
            1,
            vec![[0.25, 1.0, 3.0, 1.0]; 2].into(),
            Default::default(),
        )
        .unwrap(),
    )
    .unwrap();
    let fixed = RenderEnvironmentAsset::prepared_source_bytes();
    assert_eq!(
        fixed,
        std::mem::size_of::<xor_asset::EnvironmentPayload>()
            + std::mem::size_of::<Arc<[u8]>>()
            + 32
            + std::mem::size_of::<EnvironmentQuantization>()
    );
    let identity = HostMemory::identity_bytes(managed.asset_key()).unwrap();
    assert!(
        identity >= fixed as u64 + managed.namespace().len() as u64 + managed.key().len() as u64
    );
    let resident = HostMemory::resident_bytes(
        managed.rgba32f().len() as u64,
        managed.metadata().dynamic_capacity_bytes().unwrap(),
        identity,
    )
    .unwrap();
    let account = HostMemory::new(resident);
    managed
        .attach_host_lease(account.reserve(resident).unwrap().into_lease())
        .unwrap();
    let observer = managed
        .with_identity(managed.namespace(), managed.key(), managed.revision())
        .unwrap();
    assert_eq!(account.used_bytes(), resident);
    for (namespace, key, revision) in [
        ("world", "much-longer-identity", 73),
        ("world", "hdr", 74),
        ("changed", "hdr", 73),
    ] {
        assert_eq!(
            managed.with_identity(namespace, key, revision).unwrap_err(),
            EnvironmentAssetError::ManagedIdentityChange
        );
        assert_eq!(account.used_bytes(), resident);
    }
    drop(managed);
    assert_eq!(account.used_bytes(), resident);
    drop(observer);
    assert_eq!(account.used_bytes(), 0);
    for mode in [
        SpecularAaMode::Disabled,
        SpecularAaMode::Geometric,
        SpecularAaMode::GeometricAndTexture,
        SpecularAaMode::TextureFootprint,
    ] {
        let options = RuntimeRenderOptions::new(ProductionRendererConfig {
            // 所有模式都保留当前完整配置，包括显式容量64。
            scene_optional_pipeline_limit: 64,
            specular_aa: mode,
            ..Default::default()
        })
        .unwrap();
        let encoded =
            encode_render_asset_package(&RenderAssetSnapshot::default(), &options, limits).unwrap();
        assert_eq!(
            fixture::version(encoded.metadata()),
            crate::production::RENDER_ASSET_PACKAGE_VERSION
        );
    }
    let old = include_bytes!("../fixtures/e53-v1.meta");
    let payload = include_bytes!("../fixtures/e53-v1.bin");
    assert!(matches!(
        decode_render_asset_package(old, payload, limits),
        Err(RenderAssetPackageError::UnsupportedVersion(1))
    ));
}
