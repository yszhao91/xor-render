//! 真正走统一Reader及Importer，验证别名、旧版、完整图和依赖不丢失。
use super::*;
use crate::{AssetImporter, ImportOptions, MaterialImporter};

#[test]
fn canonical_xmt_and_mat_alias_produce_identical_payload_and_dependencies() {
    let dir = tempfile::tempdir().unwrap();
    let mut material = MaterialPayload {
        schema: MATERIAL_SCHEMA_V12.into(),
        name: "完整材质".into(),
        parent: Some("Materials/base.xmt".into()),
        ..Default::default()
    };
    material.parameters.normal_scale = Some(-2.0);
    material.parameters.alpha_mode = Some(crate::MaterialAlphaMode::Mask);
    material.parameters.roughness = Some(0.23);
    material.textures.normal = Some("Textures/normal.png".into());
    material.graph = Some(crate::MaterialGraphOverride::Disabled);
    let source = material
        .to_source_string(crate::AssetId::from_virtual_path)
        .unwrap();
    assert_eq!(MaterialPayload::from_source_str(&source).unwrap(), material);
    let importer = MaterialImporter::new();
    let mut results = Vec::new();
    for suffix in ["xmt", "MAT", "xmat", "xor-material"] {
        let path = dir.path().join(format!("surface.{suffix}"));
        std::fs::write(&path, &source).unwrap();
        let output = importer
            .import_with_source_proof(&path, &ImportOptions::default(), Some(dir.path()))
            .unwrap();
        let proof = output.source_proof.unwrap();
        assert_eq!(
            proof.main,
            crate::ImportedSourceDependency::from_bytes(dir.path(), &path, source.as_bytes())
                .unwrap()
        );
        results.push((output.data, output.dependencies));
    }
    assert!(results.windows(2).all(|w| w[0] == w[1]));
    assert_eq!(results[0].1.len(), 2);
}

#[test]
fn old_container_and_payload_are_rejected() {
    let source = MaterialPayload::default()
        .to_source_string(crate::AssetId::from_virtual_path)
        .unwrap();
    let mut native: Value = serde_json::from_str(&source).unwrap();
    native["schema_version"] = 2.into();
    native["required_capabilities"] = json!({"xor.material":2});
    assert!(MaterialPayload::from_source_str(&native.to_string()).is_err());
    for version in 1..12 {
        let old = format!("schema='xor-material/{version}'\nname='旧作者'\n");
        assert!(MaterialPayload::from_toml_str(&old).is_err());
        native["schema_version"] = 4.into();
        native["required_capabilities"] = json!({"xor.material":4});
        native["payload"]["schema"] = format!("xor-material/{version}").into();
        assert!(MaterialPayload::from_source_str(&native.to_string()).is_err());
    }
}
#[test]
fn bad_native_document_never_falls_back_or_silently_discards_dependencies() {
    let source = MaterialPayload::default()
        .to_source_string(crate::AssetId::from_virtual_path)
        .unwrap();
    let base: Value = serde_json::from_str(&source).unwrap();
    for mutate in [0, 1, 2, 3] {
        let mut doc = base.clone();
        match mutate {
            0 => doc["payload"]["parameters"]["roughness"] = json!(3),
            1 => doc["payload"]["textures"]["normal"] = json!("missing.png"),
            2 => doc["required_capabilities"] = json!({"xor.material":1}),
            _ => doc["payload"]["plugin_unknown"] = json!(true),
        }
        assert!(MaterialPayload::from_source_str(&doc.to_string()).is_err());
    }
    assert!(MaterialPayload::from_source_str("{broken").is_err());
}

#[test]
fn renamed_material_dependency_keeps_stable_id_through_cold_import_and_cached_validation() {
    let dir = tempfile::tempdir().unwrap();
    let mut identities = crate::AssetIdentityStore::open(dir.path()).unwrap();
    let original = identities.move_path("base.mat", "base.xmt").unwrap();
    let material = MaterialPayload {
        parent: Some("base.xmt".into()),
        ..Default::default()
    };
    let source = material
        .to_source_string(|uri| identities.id_for(uri))
        .unwrap();
    let wire: Value = serde_json::from_str(&source).unwrap();
    assert_eq!(
        wire["dependencies"][0]["document_id"],
        format!("asset:{:016x}", original.as_u64())
    );
    let path = dir.path().join("child.xmt");
    std::fs::write(&path, source).unwrap();
    let importer = MaterialImporter::new();
    let output = importer
        .import_with_source_proof(&path, &Default::default(), Some(dir.path()))
        .unwrap();
    assert_eq!(output.dependencies, vec![original]);
    importer
        .validate_cook_artifact_in_project(
            &output.data,
            &output.dependencies,
            dir.path(),
            output.source_proof.as_ref().unwrap(),
        )
        .unwrap();
    assert!(importer
        .validate_cook_artifact(&output.data, &output.dependencies)
        .is_err());
    let mut pipeline = crate::ImportPipeline::new()
        .with_metadata_root(dir.path())
        .unwrap();
    pipeline.register_importer(std::sync::Arc::new(MaterialImporter::new()));
    let id = crate::AssetId::from_virtual_path("child.xmt");
    let cold = pipeline
        .cook_or_reuse_as(id, &path, &Default::default(), "xmt-identity", 16 << 20)
        .unwrap();
    assert_eq!(cold.dependencies, vec![original]);
    drop(pipeline);
    let mut pipeline = crate::ImportPipeline::new()
        .with_metadata_root(dir.path())
        .unwrap();
    pipeline.register_importer(std::sync::Arc::new(MaterialImporter::new()));
    let warm = pipeline
        .cook_or_reuse_as(id, &path, &Default::default(), "xmt-identity", 16 << 20)
        .unwrap();
    assert_eq!(warm.dependencies, cold.dependencies);
    assert_eq!(pipeline.cook_artifact_cache_stats().producer_calls, 0);
}

#[test]
fn unknown_author_fields_and_false_dependency_declarations_are_rejected() {
    for source in [
        "schema=\"xor-material/12\"\nextra=1",
        "schema=\"xor-material/12\"\n[parameters]\nextra=1",
        "schema=\"xor-material/12\"\n[textures]\nextra=\"oops\"",
    ] {
        assert!(MaterialPayload::from_source_str(source).is_err());
    }
    assert!(serde_json::from_str::<crate::MaterialGraphValue>(
        r#"{"type":"scalar","value":1.0,"extra":2}"#
    )
    .is_err());
    let root = tempfile::tempdir().unwrap();
    let ids = crate::AssetIdentityStore::open(root.path()).unwrap();
    let material = MaterialPayload {
        parent: Some("base.xmt".into()),
        ..Default::default()
    };
    let source = material.to_source_string(|uri| ids.id_for(uri)).unwrap();
    let mut wire: Value = serde_json::from_str(&source).unwrap();
    wire["dependencies"][0]["document_type"] = "xor.texture".into();
    assert!(MaterialPayload::from_source_str(&wire.to_string()).is_err());
    wire["dependencies"][0]["document_type"] = "xor.material".into();
    wire["dependencies"][0]["document_id"] = "asset:0000000000000001".into();
    assert!(MaterialPayload::from_source_with_identities(&wire.to_string(), Some(&ids)).is_err());
}
