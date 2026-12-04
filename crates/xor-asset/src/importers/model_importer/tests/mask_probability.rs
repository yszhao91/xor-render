//! 真实源glTF/图片/Cook/版本；默认HardCutoff不改历史bytes和选项身份。
use super::super::*;
use super::static_fixture::Fixture;
use serde_json::json;
fn options() -> ImportOptions {
    let mut options = ImportOptions::default();
    options
        .metadata
        .insert("mask_coverage".into(), "area_hash".into());
    options
}
fn settings() -> ModelImportSettings {
    ModelImportSettings {
        mask_coverage: crate::MaterialMaskCoverage::AreaHash,
        ..Default::default()
    }
}
#[test]
fn model_mask_probability_profile_actual_cook_source_roles_and_old_wire_default() {
    let f = Fixture::new();
    let old = f.import(Default::default()).unwrap();
    assert_eq!(&old.data[8..10], &12u16.to_le_bytes());
    let area = f.import(settings()).unwrap();
    assert_eq!(&area.data[8..10], &13u16.to_le_bytes());
    let model = decode_model_payload(&area.data, Default::default()).unwrap();
    for m in model
        .materials
        .iter()
        .filter(|m| m.alpha_mode == crate::MaterialAlphaMode::Mask)
    {
        assert_eq!(m.mask_coverage(), crate::MaterialMaskCoverage::AreaHash);
        let base = m.base_color_texture.unwrap();
        let image = model
            .images
            .iter()
            .find(|i| i.image == base.image && i.recipe == base.recipe)
            .unwrap();
        assert_eq!(image.texture.mip_provenance.unwrap().version(), 3);
        assert!(image.texture.mips[0]
            .rgba8
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| matches!(p[3], 0 | 255)));
        assert!(m.texture_references().skip(1).all(|r| !matches!(
            r.recipe,
            crate::TextureMipRecipe::Color {
                alpha: crate::TextureAlphaFilter::MaskAreaProbability { .. }
            }
        )));
    }
    assert_eq!(
        encode_model_payload(&model, Default::default()).unwrap(),
        area.data
    );
    let mut downgrade = area.data.clone();
    downgrade[8..10].copy_from_slice(&12u16.to_le_bytes());
    assert!(validate_encoded_model_payload(&downgrade, Default::default()).is_err());
    assert_eq!(f.import(Default::default()).unwrap().data, old.data);
    let importer = ModelImporter::new();
    let mut explicit = ImportOptions::default();
    explicit
        .metadata
        .insert("mask_coverage".into(), "hard_cutoff".into());
    assert_eq!(
        importer.normalize_options(&explicit).unwrap().metadata,
        importer
            .normalize_options(&Default::default())
            .unwrap()
            .metadata
    );
}
#[test]
fn model_mask_probability_rejects_dynamic_and_vertex_color_before_publication() {
    let mut f = Fixture::new();
    f.json["meshes"][0]["primitives"][0]["attributes"]["COLOR_0"] = json!(2);
    assert!(f.import(settings()).is_err());
    let mut dynamic = options();
    dynamic
        .metadata
        .insert("model_profile".into(), "skinned-uv01-v1".into());
    assert!(ModelImporter::new().normalize_options(&dynamic).is_err());
    let debug = format!("{:?}", ModelImportSettings::default());
    assert!(
        !debug.contains("mask_coverage"),
        "默认producer fingerprint保持旧Debug输入"
    );
    let area_factory = ModelImporter::new().with_settings(settings());
    let mut explicit_hard = ImportOptions::default();
    explicit_hard
        .metadata
        .insert("mask_coverage".into(), "hard_cutoff".into());
    let hard = area_factory
        .normalize_options(&explicit_hard)
        .unwrap()
        .into_owned();
    assert_eq!(hard.metadata["mask_coverage"], "hard_cutoff");
    assert_eq!(
        super::super::settings::parse(&settings(), &hard)
            .unwrap()
            .mask_coverage,
        crate::MaterialMaskCoverage::HardCutoff
    );
    assert_eq!(
        area_factory.normalize_options(&hard).unwrap().metadata,
        hard.metadata
    );
}
