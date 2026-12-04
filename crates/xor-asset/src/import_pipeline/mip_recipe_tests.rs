//! 公共trait规范化、真实PNG Cook和冷重载合同，不只检查字段。
use super::*;
use crate::{
    TextureAlphaFilter, TextureImportSettings, TextureImporter, TextureMipBuildLimits,
    TextureMipRecipe, TexturePayload,
};
use std::borrow::Cow;
const PROFILE: &str = "mip-recipe-contract/1";
fn typed() -> TextureImporter {
    TextureImporter::new().with_settings(TextureImportSettings {
        srgb: true,
        max_size: 2,
        generate_mipmaps: false,
        mip_recipe: TextureMipRecipe::Color {
            alpha: TextureAlphaFilter::StraightWeighted,
        },
        ..Default::default()
    })
}
#[test]
fn normalized_mip_recipe_cook_reproduces_typed_defaults_legacy_and_atomic_failures() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("source.png");
    image::RgbaImage::from_pixel(4, 2, image::Rgba([40, 80, 120, 255]))
        .save(&path)
        .unwrap();
    let id = AssetId::from_u64(701);
    let options = ImportOptions::default();
    let old = TextureImporter::new();
    assert!(matches!(
        old.normalize_options(&options).unwrap(),
        Cow::Borrowed(_)
    ));
    let mut explicit_legacy = options.clone();
    explicit_legacy
        .metadata
        .insert("mip_recipe".into(), "legacy".into());
    assert_eq!(
        old.normalize_options(&explicit_legacy).unwrap().as_ref(),
        &options
    );
    let legacy = TexturePayload::new(
        true,
        4,
        2,
        vec![
            [40, 80, 120, 255].repeat(8),
            [40, 80, 120, 255].repeat(2),
            [40, 80, 120, 255].to_vec(),
        ],
    )
    .unwrap()
    .encode()
    .unwrap();
    assert_eq!(old.import(&path, &options).unwrap().0, legacy);
    let mut pipeline = ImportPipeline::new()
        .with_metadata_root(directory.path())
        .unwrap();
    pipeline.register_importer(Arc::new(old));
    let first_old = pipeline
        .cook_as(id, &path, &options, PROFILE, 4096)
        .unwrap();
    let old_hash = super::fingerprint::receipt(
        super::fingerprint::source(&path, 4096).unwrap(),
        PROFILE,
        &options,
        &legacy,
    );
    let document: serde_json::Value = serde_json::from_slice(
        &std::fs::read(directory.path().join(".xor/import-metadata.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        document["records"][0]["content_hash"].as_str(),
        Some(old_hash.as_str())
    );
    assert_eq!(
        pipeline
            .cook_as(id, &path, &explicit_legacy, PROFILE, 4096)
            .unwrap()
            .version,
        first_old.version
    );
    let importer = typed();
    let normalized = importer.normalize_options(&options).unwrap().into_owned();
    assert_eq!(normalized.metadata.len(), 5);
    assert_eq!(normalized.metadata["mip_recipe"], "color-alpha-weighted-v1");
    assert_eq!(normalized.metadata["max_size"], "2");
    assert_eq!(normalized.metadata["generate_mipmaps"], "false");
    assert_eq!(normalized.compression_quality, None);
    assert_eq!(
        importer.normalize_options(&normalized).unwrap().as_ref(),
        &normalized
    );
    let direct = importer.import(&path, &options).unwrap().0;
    pipeline.register_importer(Arc::new(importer));
    let cooked = pipeline
        .cook_as(id, &path, &options, PROFILE, 4096)
        .unwrap();
    assert_eq!(cooked.data, direct);
    assert_eq!(cooked.version.get(), first_old.version.get() + 1);
    assert_eq!(
        pipeline.stored_import_options(&id, &path).unwrap().unwrap(),
        normalized
    );
    drop(pipeline);
    let mut pipeline = ImportPipeline::new()
        .with_metadata_root(directory.path())
        .unwrap();
    pipeline.register_importer(Arc::new(TextureImporter::new()));
    let stored = pipeline.stored_import_options(&id, &path).unwrap().unwrap();
    let again = pipeline.cook_as(id, &path, &stored, PROFILE, 4096).unwrap();
    assert_eq!(again.data, cooked.data);
    assert_eq!(again.version, cooked.version);
    let before = std::fs::read(directory.path().join(".xor/import-metadata.json")).unwrap();
    let mut invalid = stored.clone();
    invalid
        .metadata
        .insert("mip_recipe".into(), "not-a-recipe".into());
    let missing = directory.path().join("absent.png");
    assert!(pipeline
        .cook_as(id, &missing, &invalid, PROFILE, 4096)
        .unwrap_err()
        .to_string()
        .contains("mip_recipe"));
    assert!(pipeline
        .import_as(id, &missing, &invalid)
        .unwrap_err()
        .to_string()
        .contains("mip_recipe"));
    invalid
        .metadata
        .insert("mip_recipe".into(), "data-linear-v1".into());
    assert!(pipeline
        .cook_as(id, &path, &invalid, PROFILE, 4096)
        .is_err());
    pipeline.register_importer(Arc::new(TextureImporter::new().with_mip_build_limits(
        TextureMipBuildLimits {
            max_working_bytes: 0,
            ..Default::default()
        },
    )));
    assert!(pipeline
        .cook_as(id, &path, &stored, PROFILE, 4096)
        .unwrap_err()
        .to_string()
        .contains("working"));
    assert_eq!(pipeline.get_version(&id), Some(cooked.version));
    assert_eq!(
        std::fs::read(directory.path().join(".xor/import-metadata.json")).unwrap(),
        before
    );
    // 非Legacy factory的legacy override必须保留标记，重复规范化不能复活新配方。
    let importer = typed();
    let canonical_legacy = importer
        .normalize_options(&explicit_legacy)
        .unwrap()
        .into_owned();
    assert_eq!(canonical_legacy.metadata["mip_recipe"], "legacy");
    assert_eq!(
        importer
            .normalize_options(&canonical_legacy)
            .unwrap()
            .as_ref(),
        &canonical_legacy
    );
    assert_eq!(
        &importer.import(&path, &canonical_legacy).unwrap().0[..8],
        b"XORTEX10"
    );
}
