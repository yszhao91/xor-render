//! 原两个冷包合同从聚合叶移出，行为仅随已支持环境准入迁移。
use super::*;
#[test]
fn typed_roundtrip_restores_aliases_source_bits_and_complete_config() {
    let (assets, options) = fixture::package();
    let limits = RenderAssetPackageLimits::default();
    let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
    assert_eq!(loaded.options.renderer_config(), options.renderer_config());
    assert!(!loaded.options.renderer_config().gpu_local_light_directory);
    for depth in [false, true] {
        let explicit = RuntimeRenderOptions::new(ProductionRendererConfig {
            gpu_local_light_depth: depth,
            gpu_local_light_directory: true,
            ..options.renderer_config()
        })
        .unwrap();
        for packet in [
            encode_render_asset_package(&assets, &explicit, limits).unwrap(),
            encode_render_asset_package_for_scene(
                &assets,
                &explicit,
                &crate::canvas_scene::CanvasSceneSnapshot::default(),
                limits,
            )
            .unwrap(),
        ] {
            let actual =
                decode_render_asset_package(packet.metadata(), packet.payload(), limits).unwrap();
            assert_eq!(
                actual.package_version,
                crate::production::RENDER_ASSET_PACKAGE_VERSION
            );
            assert_eq!(actual.options, explicit);
        }
    }

    let meshes = &loaded.assets.meshes;
    assert!(Arc::ptr_eq(&meshes[0].vertices, &meshes[1].vertices));
    assert!(Arc::ptr_eq(&meshes[0].vertices, &meshes[2].vertices));
    assert!(Arc::ptr_eq(&meshes[0].indices, &meshes[1].indices));
    assert!(!Arc::ptr_eq(&meshes[0].indices, &meshes[2].indices));
    assert!(meshes[0].submeshes[0].edge_indices.is_none());
    assert!(
        meshes[0].submeshes[1]
            .edge_indices
            .as_ref()
            .unwrap()
            .is_empty()
    );
    assert_eq!(meshes[0].vertices[0].uv[0].to_bits(), (-0.0f32).to_bits());
    assert_eq!(
        loaded.assets.mesh_lods[0].content_id(),
        assets.mesh_lods[0].content_id()
    );
    assert!(Arc::ptr_eq(
        &loaded.assets.textures[0].mips[0].rgba8,
        &loaded.assets.textures[1].mips[0].rgba8
    ));
    assert!(!loaded.assets.textures[1].srgb);
    assert_eq!(loaded.assets.material_instances, assets.material_instances);
    assert!(
        loaded.assets.material_instances[0]
            .overrides
            .textures
            .normal
            .is_none()
    );
    assert_eq!(meshes[2].submeshes[0].default_material.as_deref(), Some(""));
    assert_eq!(loaded.stats.vertex_bank_count, 1);
    assert_eq!(loaded.stats.index_bank_count, 3);
    assert_eq!(loaded.stats.byte_bank_count, 2);
    assert_eq!(loaded.stats, encoded.stats());
    assert!(loaded.stats.resolved_texture_name_bytes > loaded.stats.raw_texture_name_bytes);
    let again = encode_render_asset_package(&loaded.assets, &loaded.options, limits).unwrap();
    assert_eq!(again.metadata(), encoded.metadata());
    assert_eq!(again.payload(), encoded.payload());
    let empty = encode_render_asset_package(
        &RenderAssetSnapshot::default(),
        &RuntimeRenderOptions::default(),
        limits,
    )
    .unwrap();
    assert_eq!(
        u32::from_le_bytes(empty.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert_eq!(empty.metadata().len(), 344);
    let zero_payload = RenderAssetPackageLimits {
        max_payload_bytes: 0,
        max_decoded_payload_bytes: 0,
        max_blob_records: 0,
        max_asset_records: 0,
        ..limits
    };
    assert!(decode_render_asset_package(empty.metadata(), empty.payload(), zero_payload).is_ok());
}

#[test]
fn bounded_corruption_author_failures_and_cached_parent_depth_reject_whole_package() {
    use sha2::{Digest, Sha256};
    let (assets, options) = fixture::package();
    let limits = RenderAssetPackageLimits::default();
    let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
    let names_limit = RenderAssetPackageLimits {
        max_resolved_texture_name_bytes: encoded.stats().raw_texture_name_bytes,
        ..limits
    };
    assert!(encode_render_asset_package(&assets, &options, names_limit).is_err());
    assert!(
        decode_render_asset_package(encoded.metadata(), encoded.payload(), names_limit).is_err()
    );
    for constrained in [
        RenderAssetPackageLimits {
            max_metadata_bytes: 0,
            ..limits
        },
        RenderAssetPackageLimits {
            max_payload_bytes: 0,
            ..limits
        },
        RenderAssetPackageLimits {
            max_decoded_payload_bytes: 0,
            ..limits
        },
        RenderAssetPackageLimits {
            max_blob_records: 0,
            ..limits
        },
        RenderAssetPackageLimits {
            max_asset_records: 0,
            ..limits
        },
        RenderAssetPackageLimits {
            max_submesh_records: 0,
            ..limits
        },
        RenderAssetPackageLimits {
            max_mip_references: 0,
            ..limits
        },
        RenderAssetPackageLimits {
            max_lod_level_references: 0,
            ..limits
        },
        RenderAssetPackageLimits {
            max_string_bytes: 0,
            ..limits
        },
        RenderAssetPackageLimits {
            max_total_string_bytes: 0,
            ..limits
        },
        RenderAssetPackageLimits {
            max_material_parent_depth: 0,
            ..limits
        },
        RenderAssetPackageLimits {
            max_resolved_texture_name_bytes: 0,
            ..limits
        },
    ] {
        assert!(
            decode_render_asset_package(encoded.metadata(), encoded.payload(), constrained)
                .is_err()
        );
        assert!(encode_render_asset_package(&assets, &options, constrained).is_err());
    }
    let banks = u32::from_le_bytes(encoded.metadata()[56..60].try_into().unwrap()) as usize;
    let texture_start = 324 + banks * 57;
    for offset in [0, 8, 12, 92, 228, 229, texture_start + 4] {
        let mut broken = encoded.metadata().to_vec();
        broken[offset] = 255;
        assert!(decode_render_asset_package(&broken, encoded.payload(), limits).is_err());
    }
    let mut wrong_type = encoded.metadata().to_vec();
    wrong_type[texture_start + 27..texture_start + 31].copy_from_slice(&0u32.to_le_bytes());
    assert!(decode_render_asset_package(&wrong_type, encoded.payload(), limits).is_err());
    let mut overlap = encoded.metadata().to_vec();
    overlap[333..341].copy_from_slice(&1u64.to_le_bytes());
    assert!(decode_render_asset_package(&overlap, encoded.payload(), limits).is_err());
    let mut trailing = encoded.metadata().to_vec();
    trailing.push(0);
    assert!(decode_render_asset_package(&trailing, encoded.payload(), limits).is_err());
    assert!(
        decode_render_asset_package(
            &encoded.metadata()[..encoded.metadata().len() - 1],
            encoded.payload(),
            limits
        )
        .is_err()
    );
    let mut payload = encoded.payload().to_vec();
    payload[0] ^= 1;
    let mut header = encoded.metadata().to_vec();
    header[24..56].copy_from_slice(&Sha256::digest(&payload));
    assert!(matches!(
        decode_render_asset_package(&header, &payload, limits),
        Err(RenderAssetPackageError::IntegrityMismatch { record: Some(_) })
    ));
    let mut duplicate = assets.clone();
    duplicate.material_instances[0].key = "m".into();
    assert!(encode_render_asset_package(&duplicate, &options, limits).is_err());
    let mut missing = assets.clone();
    missing.mesh_lods[0].levels[0].revision += 1;
    assert!(encode_render_asset_package(&missing, &options, limits).is_err());
    let mut missing_texture = assets.clone();
    missing_texture.materials[0].textures.normal = Some("missing".into());
    assert!(encode_render_asset_package(&missing_texture, &options, limits).is_err());
    missing_texture.materials[0].textures.normal = Some(String::new());
    assert!(encode_render_asset_package(&missing_texture, &options, limits).is_err());
    let mut short_chain = assets.clone();
    short_chain.textures[0].mips.truncate(1);
    assert!(encode_render_asset_package(&short_chain, &options, limits).is_err());
    let mut unsupported = assets.clone();
    let environment = xor_asset::EnvironmentPayload::from_rgba32f(
        2,
        1,
        vec![[1.0; 4]; 2].into(),
        Default::default(),
    )
    .unwrap();
    unsupported
        .environments
        .push(RenderEnvironmentAsset::from_payload("test", "sky", 1, environment).unwrap());
    let with_hdr = encode_render_asset_package(&unsupported, &options, limits).unwrap();
    assert_eq!(
        u32::from_le_bytes(with_hdr.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let restored =
        decode_render_asset_package(with_hdr.metadata(), with_hdr.payload(), limits).unwrap();
    assert_eq!(restored.assets.environments, unsupported.environments);
    unsupported
        .environments
        .push(unsupported.environments[0].clone());
    assert!(encode_render_asset_package(&unsupported, &options, limits).is_err());
    let mut too_deep = assets.clone();
    let mut child = too_deep.material_instances[0].clone();
    child.key = "child".into();
    child.parent = "i".into();
    too_deep.material_instances.push(child);
    let depth_one = RenderAssetPackageLimits {
        max_material_parent_depth: 1,
        ..limits
    };
    assert!(encode_render_asset_package(&too_deep, &options, depth_one).is_err());
    let again = encode_render_asset_package(&assets, &options, limits).unwrap();
    assert_eq!(again.metadata(), encoded.metadata());
    assert_eq!(again.payload(), encoded.payload());
}
