//! 新来源标签不复制配方枚举；验证新版本、原bank别名与失败前置合同。
use super::{bc7::fixture as bc7_fixture, *};
use xor_asset::{
    TextureAlphaFilter as Alpha, TextureMipProvenance as Provenance, TextureMipRecipe as Recipe,
    TextureNormalY as NormalY,
};

fn version(metadata: &[u8]) -> u32 {
    u32::from_le_bytes(metadata[8..12].try_into().unwrap())
}

#[test]
fn e55_v3_preserves_all_provenance_tags_config_and_shared_raw_bc_owners() {
    let template = bc7_fixture::texture();
    let recipes = [
        Recipe::Color {
            alpha: Alpha::Independent,
        },
        Recipe::Color {
            alpha: Alpha::StraightWeighted,
        },
        Recipe::LinearData,
        Recipe::TangentNormal {
            source_y: NormalY::Positive,
        },
        Recipe::TangentNormal {
            source_y: NormalY::Negative,
        },
    ];
    let mut textures: Vec<_> = recipes
        .into_iter()
        .enumerate()
        .map(|(index, recipe)| {
            let mut texture = template.clone();
            texture.key = format!("source-{index}");
            texture.mip_provenance = Some(Provenance::v1(recipe).unwrap());
            if index >= 2 {
                texture.srgb = false;
                texture.cooked_bc7 = None;
            }
            texture
        })
        .collect();
    let mut legacy = template.clone();
    legacy.key = "legacy".into();
    textures.push(legacy);
    let assets = RenderAssetSnapshot {
        textures,
        ..Default::default()
    };
    let options = RuntimeRenderOptions::new(ProductionRendererConfig {
        material_texture_encoding: MaterialTextureEncodingPolicy::PreferBc7,
        scene_optional_pipeline_limit: 64,
        geometry_budget_bytes: 0,
        resident_texture_budget_bytes: 0,
        target_budget_bytes: 0,
        scene_table_budget_bytes: 0,
        ..Default::default()
    })
    .unwrap();
    let limits = RenderAssetPackageLimits::default();
    let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
    assert_eq!(
        version(encoded.metadata()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
    assert_eq!(loaded.options.renderer_config(), options.renderer_config());
    for (original, decoded) in assets.textures.iter().zip(&loaded.assets.textures) {
        assert_eq!(decoded.mip_provenance, original.mip_provenance);
        assert_eq!(decoded.revision, original.revision);
        assert_eq!(decoded.srgb, original.srgb);
        for level in 0..4 {
            assert_eq!(decoded.mips[level].rgba8, original.mips[level].rgba8);
            assert!(Arc::ptr_eq(
                &decoded.mips[level].rgba8,
                &loaded.assets.textures[0].mips[level].rgba8
            ));
        }
    }
    let chain = |index: usize| loaded.assets.textures[index].cooked_bc7.as_ref().unwrap();
    assert!(Arc::ptr_eq(chain(0), chain(1)));
    assert!(Arc::ptr_eq(chain(0), chain(5)));
    assert_eq!(
        chain(0).encoded_payload_digest,
        template.cooked_bc7.as_ref().unwrap().encoded_payload_digest
    );
    assert_eq!(loaded.stats.decoded_unique_payload_bytes, 340 + 112);
    assert_eq!(loaded.stats.byte_bank_count, 8);
    let mut without_provenance = assets.clone();
    for texture in &mut without_provenance.textures {
        texture.mip_provenance = None;
    }
    let legacy_encoded =
        encode_render_asset_package(&without_provenance, &options, limits).unwrap();
    assert_eq!(
        version(legacy_encoded.metadata()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert_eq!(legacy_encoded.payload(), encoded.payload());
    let mut restored = (*loaded.assets).clone();
    for texture in &mut restored.textures {
        texture.mip_provenance = None;
    }
    let restored = encode_render_asset_package(&restored, &loaded.options, limits).unwrap();
    assert_eq!(restored.metadata(), legacy_encoded.metadata());
    assert_eq!(restored.payload(), legacy_encoded.payload());
}

#[test]
fn e55_v3_rejects_noncanonical_provenance_and_keeps_joint_payload_limits() {
    let mut texture = bc7_fixture::texture();
    texture.srgb = false;
    texture.cooked_bc7 = None;
    texture.mip_provenance = Some(Provenance::v1(Recipe::LinearData).unwrap());
    let assets = RenderAssetSnapshot {
        textures: vec![texture],
        ..Default::default()
    };
    let limits = RenderAssetPackageLimits::default();
    // 固定V3 wire畸形输入合同不跟随产品默认容量迁移。
    let options = RuntimeRenderOptions::new(ProductionRendererConfig {
        scene_optional_pipeline_limit: 64,
        ..Default::default()
    })
    .unwrap();
    let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
    let banks = u32::from_le_bytes(encoded.metadata()[56..60].try_into().unwrap()) as usize;
    let texture_start = 324 + banks * 57;
    let provenance_offset = texture_start + 4 + assets.textures[0].key.len() + 8 + 1;
    // 定位实际wire，独立写坏bool、版本、标签和srgb，不调用被测配方映射造oracle。
    assert_eq!(
        &encoded.metadata()[provenance_offset..provenance_offset + 4],
        &[1, 1, 0, 3]
    );
    for (offset, byte) in [
        (8, 5),
        (provenance_offset, 2),
        (provenance_offset + 1, 2),
        (provenance_offset + 3, 0),
        (provenance_offset + 3, 6),
        (provenance_offset - 1, 1),
    ] {
        let mut broken = encoded.metadata().to_vec();
        broken[offset] = byte;
        assert!(decode_render_asset_package(&broken, encoded.payload(), limits).is_err());
    }
    for end in provenance_offset..provenance_offset + 4 {
        assert!(
            decode_render_asset_package(&encoded.metadata()[..end], encoded.payload(), limits)
                .is_err()
        );
    }
    let lowered = RenderAssetPackageLimits {
        max_decoded_payload_bytes: 339,
        ..limits
    };
    assert!(decode_render_asset_package(encoded.metadata(), encoded.payload(), lowered).is_err());
    assert!(encode_render_asset_package(&assets, &options, lowered).is_err());
    let mut invalid = assets.clone();
    invalid.textures[0].srgb = true;
    assert!(encode_render_asset_package(&invalid, &options, limits).is_err());
    assert!(matches!(
        invalid.textures[0].validate(),
        Err(RenderTextureValidationError::InvalidMipProvenance(_))
    ));
    let again = encode_render_asset_package(&assets, &options, limits).unwrap();
    assert_eq!(again.metadata(), encoded.metadata());
    assert_eq!(again.payload(), encoded.payload());
}
