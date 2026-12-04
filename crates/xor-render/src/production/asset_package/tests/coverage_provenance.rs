//! Cutoff来源参数真实冷wire往返；历史来源不追加任何参数。
use super::*;
use xor_asset::{TextureAlphaFilter, TextureMipProvenance, TextureMipRecipe};

fn assets(cutoff: f32, factor: f32) -> RenderAssetSnapshot {
    let recipe = TextureMipRecipe::Color {
        alpha: TextureAlphaFilter::cutoff_coverage(cutoff, factor).unwrap(),
    };
    RenderAssetSnapshot {
        textures: vec![RenderTextureAsset {
            key: "coverage-source".into(),
            revision: 7,
            srgb: true,
            // 全覆盖单像素过滤不改变字节；参数仍必须如实保存。
            mips: vec![RenderTextureMip {
                width: 1,
                height: 1,
                rgba8: Arc::from([120, 80, 40, 255]),
            }],
            mip_provenance: Some(TextureMipProvenance::for_recipe(recipe).unwrap()),
            cooked_bc7: None,
        }],
        ..Default::default()
    }
}

#[test]
fn coverage_provenance_cold_wire_keeps_cutoff_factor_bytes_and_strict_limits() {
    let limits = RenderAssetPackageLimits::default();
    let options = RuntimeRenderOptions::new(ProductionRendererConfig {
        scene_optional_pipeline_limit: 64,
        ..Default::default()
    })
    .unwrap();
    let source = assets(0.5, 0.75);
    let encoded = encode_render_asset_package(&source, &options, limits).unwrap();
    let mut expected = vec![1, 2, 0, 6];
    expected.extend(0.5f32.to_bits().to_le_bytes());
    expected.extend(0.75f32.to_bits().to_le_bytes());
    let matches: Vec<_> = encoded
        .metadata()
        .windows(expected.len())
        .enumerate()
        .filter(|(_, bytes)| *bytes == expected)
        .map(|(offset, _)| offset)
        .collect();
    assert_eq!(matches.len(), 1, "独立原始字节oracle必须找到完整来源记录");
    let offset = matches[0];
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
    assert_eq!(
        loaded.assets.textures[0].mip_provenance,
        source.textures[0].mip_provenance
    );
    assert_eq!(
        loaded.assets.textures[0].mips[0].rgba8.as_ref(),
        &[120, 80, 40, 255]
    );
    let again = encode_render_asset_package(&loaded.assets, &loaded.options, limits).unwrap();
    assert_eq!(again.metadata(), encoded.metadata());
    assert_eq!(again.payload(), encoded.payload());
    for (relative, bytes) in [
        (1, vec![1]),
        (3, vec![7]),
        (4, f32::NAN.to_bits().to_le_bytes().to_vec()),
        (8, 1.01f32.to_bits().to_le_bytes().to_vec()),
    ] {
        let mut invalid = encoded.metadata().to_vec();
        invalid[offset + relative..offset + relative + bytes.len()].copy_from_slice(&bytes);
        assert!(decode_render_asset_package(&invalid, encoded.payload(), limits).is_err());
    }
    for end in offset + 4..offset + 12 {
        assert!(
            decode_render_asset_package(&encoded.metadata()[..end], encoded.payload(), limits)
                .is_err()
        );
    }
    let zero = RenderAssetPackageLimits {
        max_decoded_payload_bytes: 0,
        ..limits
    };
    assert!(encode_render_asset_package(&source, &options, zero).is_err());
    assert!(decode_render_asset_package(encoded.metadata(), encoded.payload(), zero).is_err());
    let mut invalid = source.clone();
    invalid.textures[0].mip_provenance = Some(
        serde_json::from_value(serde_json::json!({
            "version": 2,
            "recipe": {"Color": {"alpha": {"CutoffCoverage": {
                "cutoff_bits": f32::NAN.to_bits(), "alpha_factor_bits": 1f32.to_bits()
            }}}}
        }))
        .unwrap(),
    );
    assert!(
        invalid.textures[0].validate().is_err(),
        "损坏Some仍在冷边界拒绝"
    );
    assert!(encode_render_asset_package(&invalid, &options, limits).is_err());
}

#[test]
fn coverage_provenance_keeps_legacy_color_source_wire_identity() {
    for alpha in [
        TextureAlphaFilter::Independent,
        TextureAlphaFilter::StraightWeighted,
    ] {
        let recipe = TextureMipRecipe::Color { alpha };
        let current = TextureMipProvenance::for_recipe(recipe).unwrap();
        assert_eq!(current, TextureMipProvenance::v1(recipe).unwrap());
        assert_eq!(current.version(), 1);
        assert!(current.wire_parameters().is_none());
    }
}
