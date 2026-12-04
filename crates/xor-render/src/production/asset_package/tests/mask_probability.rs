//! 面积概率只选择V32；旧Hard字段和旧包字节形状不被新Default改变。
use super::*;
use xor_asset::{
    MaterialMaskCoverage as Coverage, TextureAlphaFilter, TextureMipProvenance, TextureMipRecipe,
};

fn options() -> RuntimeRenderOptions {
    RuntimeRenderOptions::new(ProductionRendererConfig {
        scene_optional_pipeline_limit: 64,
        ..Default::default()
    })
    .unwrap()
}
fn probability() -> RenderAssetSnapshot {
    let recipe = TextureMipRecipe::Color {
        alpha: TextureAlphaFilter::mask_area_probability(0.5, 0.75).unwrap(),
    };
    RenderAssetSnapshot {
        textures: vec![RenderTextureAsset {
            key: "p".into(),
            revision: 7,
            srgb: true,
            cooked_bc7: None,
            mip_provenance: Some(TextureMipProvenance::for_recipe(recipe).unwrap()),
            mips: vec![RenderTextureMip {
                width: 1,
                height: 1,
                rgba8: Arc::from([188, 0, 0, 128]),
            }],
        }],
        materials: vec![RenderMaterialAsset {
            named_parameters: Default::default(),
            key: "m".into(),
            revision: 9,
            label: "面积概率".into(),
            program: None,
            surface: RenderMaterialSurface {
                alpha_mode: RenderAlphaMode::Mask,
                alpha_cutoff: 0.5,
                base_color: [1., 1., 1., 0.75],
                mask_coverage: Coverage::AreaHash,
                ..Default::default()
            },
            textures: RenderMaterialTextures {
                base_color: Some("p".into()),
                ..Default::default()
            },
        }],
        ..Default::default()
    }
}

#[test]
fn mask_probability_v32_wire_preserves_mode_recipe_and_rejects_old_reader_or_budget() {
    let assets = probability();
    let limits = RenderAssetPackageLimits::default();
    let encoded = encode_render_asset_package(&assets, &options(), limits).unwrap();
    assert_eq!(
        u32::from_le_bytes(encoded.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
    assert_eq!(
        loaded.assets.materials[0].surface.mask_coverage,
        Coverage::AreaHash
    );
    assert_eq!(
        loaded.assets.textures[0].mip_provenance,
        assets.textures[0].mip_provenance
    );
    assert_eq!(
        loaded.assets.textures[0].mips[0].rgba8.as_ref(),
        &[188, 0, 0, 128]
    );
    let again = encode_render_asset_package(&loaded.assets, &loaded.options, limits).unwrap();
    assert_eq!(again.metadata(), encoded.metadata());
    assert_eq!(again.payload(), encoded.payload());
    let mut downgraded = encoded.metadata().to_vec();
    downgraded[8..12].copy_from_slice(&31u32.to_le_bytes());
    assert!(decode_render_asset_package(&downgraded, encoded.payload(), limits).is_err());
    let low = RenderAssetPackageLimits {
        max_decoded_payload_bytes: 3,
        ..limits
    };
    assert!(encode_render_asset_package(&assets, &options(), low).is_err());
    assert!(decode_render_asset_package(encoded.metadata(), encoded.payload(), low).is_err());
}

#[test]
fn mask_probability_hard_default_old_v1_and_explicit_reset_inherit_are_distinct() {
    let hard = RenderMaterialSurface::default();
    let json = serde_json::to_value(&hard).unwrap();
    assert!(json.get("mask_coverage").is_none());
    assert_eq!(
        serde_json::from_value::<RenderMaterialSurface>(json).unwrap(),
        hard
    );
    let limits = RenderAssetPackageLimits::default();
    let old =
        encode_render_asset_package(&RenderAssetSnapshot::default(), &options(), limits).unwrap();
    assert_eq!(
        u32::from_le_bytes(old.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let decoded = decode_render_asset_package(old.metadata(), old.payload(), limits).unwrap();
    let again = encode_render_asset_package(&decoded.assets, &decoded.options, limits).unwrap();
    assert_eq!(again.metadata(), old.metadata());
    assert_eq!(again.payload(), old.payload());
    let mut assets = probability();
    assets.material_instances = vec![
        RenderMaterialInstanceAsset {
            key: "inherit".into(),
            revision: 1,
            label: "继承".into(),
            parent: "m".into(),
            overrides: Default::default(),
        },
        RenderMaterialInstanceAsset {
            key: "reset".into(),
            revision: 1,
            label: "重置".into(),
            parent: "m".into(),
            overrides: RenderMaterialOverrides {
                mask_coverage: Some(Coverage::HardCutoff),
                ..Default::default()
            },
        },
    ];
    let encoded = encode_render_asset_package(&assets, &options(), limits).unwrap();
    let decoded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
    assert_eq!(
        decoded.assets.material_instances[0].overrides.mask_coverage,
        None
    );
    assert_eq!(
        decoded.assets.material_instances[1].overrides.mask_coverage,
        Some(Coverage::HardCutoff)
    );
    let library = CompiledMaterialLibrary::compile(&decoded.assets);
    assert!(library.issues().is_empty());
    assert_eq!(
        library.get("inherit").unwrap().surface.mask_coverage,
        Coverage::AreaHash
    );
    assert_eq!(
        library.get("reset").unwrap().surface.mask_coverage,
        Coverage::HardCutoff
    );
}

#[test]
fn mask_probability_invalid_pair_refuses_hard_fallback_or_factor_cutoff_reinterpretation() {
    let assets = probability();
    let material = &assets.materials[0];
    let p = assets.textures[0].mip_provenance;
    validate_material_mask_coverage(&material.surface, &material.textures, false, p).unwrap();
    let mut hard = material.surface.clone();
    hard.mask_coverage = Coverage::HardCutoff;
    let error = validate_material_mask_coverage(&hard, &material.textures, false, p).unwrap_err();
    assert_eq!(error.slot, "base_color");
    assert!(error.reason.contains("不能绑定HardCutoff"));
    for (cutoff, factor) in [(0.4, 0.75), (0.5, 1.0)] {
        let mut changed = material.surface.clone();
        changed.alpha_cutoff = cutoff;
        changed.base_color[3] = factor;
        assert!(validate_material_mask_coverage(&changed, &material.textures, false, p).is_err());
    }
}
