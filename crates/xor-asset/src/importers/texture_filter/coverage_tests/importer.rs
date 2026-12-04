use super::*;
use crate::{
    AssetId, AssetImporter, ImportOptions, ImportPipeline, TextureImporter,
    TextureRoleImportRequest,
};
use std::sync::Arc;

#[test]
fn real_png_coverage_cook_reloads_identity_and_verified_cutoff_roles_without_changing_old_wire() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("mask.png");
    let pixels = [255, 0, 255, 0, 0].map(|a| [255, 0, 0, a]);
    let raw = pixels.iter().flatten().copied().collect::<Vec<_>>();
    image::RgbaImage::from_raw(5, 1, raw)
        .unwrap()
        .save(&path)
        .unwrap();
    let importer = TextureImporter::new();
    let mut options = ImportOptions::default();
    options.metadata.insert(
        "mip_recipe".into(),
        recipe(0.5, 1.0).metadata_value().unwrap(),
    );
    let normalized = importer.normalize_options(&options).unwrap().into_owned();
    assert_eq!(
        normalized.metadata["mip_recipe"],
        "color-alpha-coverage-v2:3f000000:3f800000"
    );
    assert_eq!(
        importer.normalize_options(&normalized).unwrap().as_ref(),
        &normalized
    );
    let wire = importer.import(&path, &options).unwrap().0;
    assert_eq!(
        TexturePayload::encoded_mip_provenance(&wire)
            .unwrap()
            .unwrap()
            .version(),
        2
    );
    let id = AssetId::from_u64(712);
    let mut pipeline = ImportPipeline::new()
        .with_metadata_root(directory.path())
        .unwrap();
    pipeline.register_importer(Arc::new(importer));
    let cooked = pipeline
        .cook_as(id, &path, &options, "coverage-contract/v2", 4096)
        .unwrap();
    assert_eq!(cooked.data, wire);
    // 普通纹理原Importer没有扩展proof；不以coverage改变旧receipt协议。
    assert!(cooked.source_proof.is_none());
    let stored = pipeline.stored_import_options(&id, &path).unwrap().unwrap();
    drop(pipeline);
    let mut pipeline = ImportPipeline::new()
        .with_metadata_root(directory.path())
        .unwrap();
    pipeline.register_importer(Arc::new(TextureImporter::new()));
    let reload = pipeline
        .cook_as(id, &path, &stored, "coverage-contract/v2", 4096)
        .unwrap();
    assert_eq!(reload.data, cooked.data);
    assert_eq!(reload.version, cooked.version);
    assert_eq!(reload.source_proof, cooked.source_proof);

    let roles = TextureRoleImportRequest {
        recipes: vec![recipe(0.5, 1.0), recipe(0.75, 1.0)],
        max_source_bytes: 4096,
        limits: TextureMipBuildLimits::default(),
        retained_source_bytes: 0,
    };
    let result = pipeline
        .cook_texture_roles_as(
            id,
            &path,
            &ImportOptions::default(),
            "coverage-roles/v2",
            &roles,
        )
        .unwrap();
    assert_eq!(result.roles.len(), 2);
    let proof = result.imported.source_proof.as_ref().unwrap();
    assert_eq!(proof.main.bytes, std::fs::metadata(&path).unwrap().len());
    crate::verify_imported_source_proof(directory.path(), &path, proof, 4096).unwrap();
    assert_eq!(
        pipeline.stored_source_proof(&id, &path).unwrap().as_ref(),
        Some(proof)
    );
    assert!(result
        .roles
        .iter()
        .all(|role| TexturePayload::encoded_mip_provenance(&role.data)
            .unwrap()
            .unwrap()
            .recipe()
            == role.recipe));
    assert_ne!(result.roles[0].data, result.roles[1].data);
    // primary继续真实旧Legacy，不被用途目录改写成新算法。
    assert_eq!(&result.imported.data[..8], b"XORTEX10");
    let old = TextureImporter::new()
        .import(&path, &ImportOptions::default())
        .unwrap()
        .0;
    assert_eq!(result.imported.data, old);
    let before = std::fs::read(directory.path().join(".xor/import-metadata.json")).unwrap();
    let version = pipeline.get_version(&id);
    let mut invalid = normalized;
    invalid.metadata.insert(
        "mip_recipe".into(),
        "color-alpha-coverage-v2:7fc00000:3f800000".into(),
    );
    assert!(pipeline
        .cook_as(id, &path, &invalid, "coverage-contract/v2", 4096)
        .is_err());
    assert_eq!(pipeline.get_version(&id), version);
    assert_eq!(
        std::fs::read(directory.path().join(".xor/import-metadata.json")).unwrap(),
        before
    );
}
