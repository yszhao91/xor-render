use super::super::*;
use crate::production::*;
use sha2::{Digest, Sha256};
use std::sync::Arc;
#[path = "bc7_fixture.rs"]
pub(super) mod fixture;

#[test]
fn e53_frozen_v1_bytes_are_rejected_without_rewriting_evidence() {
    let metadata = include_bytes!("fixtures/e53-v1.meta");
    let payload = include_bytes!("fixtures/e53-v1.bin");
    assert_eq!(u32::from_le_bytes(metadata[8..12].try_into().unwrap()), 1);
    let limits = RenderAssetPackageLimits::default();
    assert!(matches!(
        decode_render_asset_package(metadata, payload, limits),
        Err(RenderAssetPackageError::UnsupportedVersion(1))
    ));
}

#[test]
fn bc7_v2_restores_distinct_and_shared_owners_and_joint_cost_with_full_options() {
    let texture = fixture::texture();
    let mut alias = texture.clone();
    alias.key = "alias".into();
    let mut independent = texture.clone();
    independent.key = "independent".into();
    independent.cooked_bc7 = Some(Arc::new((**texture.cooked_bc7.as_ref().unwrap()).clone()));
    assert_eq!(texture, texture.clone());
    let mut same_key_other_owner = independent.clone();
    same_key_other_owner.key = texture.key.clone();
    assert_ne!(texture, same_key_other_owner);
    let assets = RenderAssetSnapshot {
        textures: vec![texture, alias, independent],
        ..Default::default()
    };
    let limits = RenderAssetPackageLimits::default();
    for policy in [
        MaterialTextureEncodingPolicy::Rgba8,
        MaterialTextureEncodingPolicy::PreferBc7,
        MaterialTextureEncodingPolicy::RequireBc7,
    ] {
        let options = RuntimeRenderOptions::new(ProductionRendererConfig {
            material_texture_encoding: policy,
            scene_optional_pipeline_limit: 64,
            geometry_budget_bytes: 0,
            target_budget_bytes: 0,
            resident_texture_budget_bytes: 0,
            scene_table_budget_bytes: 0,
            ..Default::default()
        })
        .unwrap();
        let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
        assert_eq!(
            u32::from_le_bytes(encoded.metadata()[8..12].try_into().unwrap()),
            crate::production::RENDER_ASSET_PACKAGE_VERSION
        );
        let loaded =
            decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
        assert_eq!(loaded.options.renderer_config(), options.renderer_config());
        let chain = |i: usize| loaded.assets.textures[i].cooked_bc7.as_ref().unwrap();
        assert!(Arc::ptr_eq(chain(0), chain(1)));
        assert!(!Arc::ptr_eq(chain(0), chain(2)));
        for level in 0..4 {
            assert!(Arc::ptr_eq(
                &chain(0).mips[level].blocks,
                &chain(2).mips[level].blocks
            ));
            assert!(Arc::ptr_eq(
                &loaded.assets.textures[0].mips[level].rgba8,
                &loaded.assets.textures[2].mips[level].rgba8
            ));
            assert_eq!(
                chain(0).mips[level].blocks.as_ref(),
                assets.textures[0].cooked_bc7.as_ref().unwrap().mips[level]
                    .blocks
                    .as_ref()
            );
        }
        assert_eq!(loaded.stats.payload_bytes, 340 + 112);
        assert_eq!(loaded.stats.decoded_unique_payload_bytes, 340 + 112);
        assert_eq!(loaded.stats.byte_bank_count, 8);
        let again = encode_render_asset_package(&loaded.assets, &loaded.options, limits).unwrap();
        assert_eq!(again.metadata(), encoded.metadata());
        assert_eq!(again.payload(), encoded.payload());
        for constrained in [
            RenderAssetPackageLimits {
                max_payload_bytes: 451,
                ..limits
            },
            RenderAssetPackageLimits {
                max_decoded_payload_bytes: 451,
                ..limits
            },
            RenderAssetPackageLimits {
                max_mip_references: 23,
                ..limits
            },
        ] {
            assert!(encode_render_asset_package(&assets, &options, constrained).is_err());
            assert!(
                decode_render_asset_package(encoded.metadata(), encoded.payload(), constrained)
                    .is_err()
            );
        }
    }
    // None是明确Absent；Require的实际Device能力与初帧准入仍由GPU计划决定。
    let options = RuntimeRenderOptions::new(ProductionRendererConfig {
        material_texture_encoding: MaterialTextureEncodingPolicy::RequireBc7,
        ..Default::default()
    })
    .unwrap();
    let absent = RenderAssetSnapshot {
        textures: vec![RenderTextureAsset {
            cooked_bc7: None,
            ..fixture::texture()
        }],
        ..Default::default()
    };
    let encoded = encode_render_asset_package(&absent, &options, limits).unwrap();
    assert!(
        decode_render_asset_package(encoded.metadata(), encoded.payload(), limits)
            .unwrap()
            .assets
            .textures[0]
            .cooked_bc7
            .is_none()
    );
}

#[test]
fn bc7_bad_some_and_wire_identities_reject_before_typed_payload_publication() {
    let limits = RenderAssetPackageLimits::default();
    // 本合同针对固定V2偏移；显式保留该历史wire额度。
    let options = RuntimeRenderOptions::new(ProductionRendererConfig {
        scene_optional_pipeline_limit: 64,
        ..Default::default()
    })
    .unwrap();
    let mut texture = fixture::texture();
    Arc::make_mut(texture.cooked_bc7.as_mut().unwrap()).author_mips_digest[0] ^= 1;
    assert!(matches!(
        texture.validate(),
        Err(RenderTextureValidationError::InvalidCookedBc7(_))
    ));
    texture.key.clear();
    texture.mips[0].rgba8 = Arc::from([]);
    // 即使还存在旧raw/key错误，也必须先报告坏Some，不能掉入checker。
    assert!(matches!(
        texture.validate(),
        Err(RenderTextureValidationError::InvalidCookedBc7(_))
    ));
    assert!(
        encode_render_asset_package(
            &RenderAssetSnapshot {
                textures: vec![texture],
                ..Default::default()
            },
            &options,
            limits
        )
        .is_err()
    );
    let assets = RenderAssetSnapshot {
        textures: vec![fixture::texture()],
        ..Default::default()
    };
    let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
    let bank_count = u32::from_le_bytes(encoded.metadata()[56..60].try_into().unwrap()) as usize;
    let chain = 324 + bank_count * 57 + 4 + 3 + 8 + 1 + 1 + 4 + 4 * 12;
    for offset in [
        8,
        229,
        chain,
        chain + 1,
        chain + 5,
        chain + 69,
        chain + 101,
        chain + 105,
    ] {
        let mut metadata = encoded.metadata().to_vec();
        metadata[offset] ^= 255;
        assert!(
            decode_render_asset_package(&metadata, encoded.payload(), limits).is_err(),
            "offset {offset}"
        );
    }
    // 即使外payload和bank摘要被同步篡改，内作者派生配对仍拒绝。
    let mut payload = encoded.payload().to_vec();
    payload[0] ^= 1;
    let mut metadata = encoded.metadata().to_vec();
    metadata[24..56].copy_from_slice(&Sha256::digest(&payload));
    metadata[324 + 25..324 + 57].copy_from_slice(&Sha256::digest(&payload[..256]));
    assert!(decode_render_asset_package(&metadata, &payload, limits).is_err());
    let mut duplicate = assets.textures[0].clone();
    duplicate.key = "alias".into();
    let pair = RenderAssetSnapshot {
        textures: vec![assets.textures[0].clone(), duplicate],
        ..Default::default()
    };
    let encoded = encode_render_asset_package(&pair, &options, limits).unwrap();
    let second_chain = chain + 1 + 4 + 96 + 4 + 4 * 12 + 4 + 5 + 8 + 1 + 1 + 4 + 4 * 12;
    let mut metadata = encoded.metadata().to_vec();
    metadata[second_chain + 38] ^= 1;
    assert!(decode_render_asset_package(&metadata, encoded.payload(), limits).is_err());
}
