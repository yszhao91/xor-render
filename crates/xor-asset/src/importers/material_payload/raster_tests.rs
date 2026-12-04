//! 同一当前XMT/TOML Reader与真实Cook保留栅格覆盖及显式继承。
use super::*;
use crate::{AssetId, AssetImporter, ImportOptions, ImportPipeline, MaterialImporter};
use serde_json::{json, Value};
use std::{fs, sync::Arc};

fn author() -> MaterialPayload {
    let mut payload = MaterialPayload {
        schema: MATERIAL_SCHEMA_V12.into(),
        name: "双面树叶".into(),
        ..Default::default()
    };
    payload.parameters.double_sided = Some(true);
    payload.parameters.alpha_mode = Some(crate::MaterialAlphaMode::Mask);
    payload.parameters.mask_coverage = Some(crate::MaterialMaskCoverage::AreaHash);
    payload
}

#[test]
fn raster_author_fields_roundtrip_xmt_toml_and_real_cold_warm_cook() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let pipeline = || {
        let mut p = ImportPipeline::new().with_metadata_root(root).unwrap();
        p.register_importer(Arc::new(MaterialImporter::new()));
        p
    };
    for reset in [false, true] {
        let mut payload = author();
        if reset {
            payload.parent = Some("base.xmt".into());
            payload.parameters.double_sided = Some(false);
            payload.parameters.mask_coverage = Some(crate::MaterialMaskCoverage::HardCutoff);
        }
        let toml = toml::to_string(&payload).unwrap();
        assert_eq!(MaterialPayload::from_source_str(&toml).unwrap(), payload);
        let source = payload
            .to_source_string(AssetId::from_virtual_path)
            .unwrap();
        assert_eq!(MaterialPayload::from_source_str(&source).unwrap(), payload);
        let relative = if reset { "reset.xmt" } else { "base.xmt" };
        let path = root.join(relative);
        fs::write(&path, &source).unwrap();
        let cook = |p: &ImportPipeline| {
            p.cook_or_reuse_as(
                AssetId::from_virtual_path(relative),
                &path,
                &ImportOptions::default(),
                "xmt-raster-author/1",
                16 << 20,
            )
            .unwrap()
        };
        let cold_pipeline = pipeline();
        let cold = cook(&cold_pipeline);
        assert_eq!(cold_pipeline.cook_artifact_cache_stats().producer_calls, 1);
        assert_eq!(
            serde_json::from_slice::<MaterialPayload>(&cold.data).unwrap(),
            payload
        );
        drop(cold_pipeline);
        let warm_pipeline = pipeline();
        let warm = cook(&warm_pipeline);
        assert_eq!(warm_pipeline.cook_artifact_cache_stats().producer_calls, 0);
        assert_eq!(warm.data, cold.data);
        assert_eq!(warm.source_proof, cold.source_proof);
        assert_eq!(fs::read(&path).unwrap(), source.as_bytes());
    }
}

#[test]
fn old_schema_is_rejected_even_for_explicit_default_overrides() {
    let source = author()
        .to_source_string(AssetId::from_virtual_path)
        .unwrap();
    let native: Value = serde_json::from_str(&source).unwrap();
    for schema in [
        "xor-material/1",
        "xor-material/2",
        "xor-material/3",
        "xor-material/4",
        "xor-material/5",
        "xor-material/6",
        "xor-material/7",
        "xor-material/8",
        "xor-material/9",
    ] {
        for (name, value) in [
            ("double_sided", json!(false)),
            ("double_sided", json!(true)),
            ("mask_coverage", json!("hard_cutoff")),
            ("mask_coverage", json!("area_hash")),
        ] {
            let mut wire = serde_json::to_value(MaterialPayload::default()).unwrap();
            wire["schema"] = schema.into();
            wire["parameters"][name] = value.clone();
            let payload: MaterialPayload = serde_json::from_value(wire).unwrap();
            assert!(payload.validate().is_err(), "{schema}/{name}");
            assert!(payload
                .to_source_string(AssetId::from_virtual_path)
                .is_err());
            let toml = toml::to_string(&payload).unwrap();
            assert!(MaterialPayload::from_source_str(&toml).is_err());
            let mut native = native.clone();
            native["payload"]["schema"] = schema.into();
            native["payload"]["parameters"][name] = value;
            assert!(MaterialPayload::from_source_str(&native.to_string()).is_err());
        }
    }
}

#[test]
fn raster_unknown_values_and_wrong_types_never_become_inheritance() {
    let source = author()
        .to_source_string(AssetId::from_virtual_path)
        .unwrap();
    let original: Value = serde_json::from_str(&source).unwrap();
    for (name, invalid) in [
        ("double_sided", json!(1)),
        ("double_sided", json!("false")),
        ("mask_coverage", json!(false)),
        ("mask_coverage", json!("AreaHash")),
        ("mask_coverage", json!("unknown")),
        ("mask_coverage", json!({"kind":"hard_cutoff"})),
    ] {
        let mut changed = original.clone();
        changed["payload"]["parameters"][name] = invalid;
        assert!(
            serde_json::from_value::<MaterialParameterPayload>(
                changed["payload"]["parameters"].clone()
            )
            .is_err(),
            "{name}"
        );
        assert!(
            MaterialPayload::from_source_str(&changed.to_string()).is_err(),
            "{name}"
        );
    }
    for parameters in [
        "double_sided = 1",
        "double_sided = 'false'",
        "mask_coverage = 'unknown'",
        "mask_coverage = 'AreaHash'",
        "mask_coverage = false",
    ] {
        let source = format!("schema='{MATERIAL_SCHEMA_V12}'\n[parameters]\n{parameters}\n");
        assert!(
            MaterialPayload::from_source_str(&source).is_err(),
            "{parameters}"
        );
    }
}

#[test]
fn absent_raster_fields_keep_current_default_bytes_and_import_semantics() {
    // 当前默认Cook的精确JSON；None字段不增加伪覆盖键。
    let expected = concat!(
        "{\"schema\":\"xor-material/12\",\"domain\":\"surface\",\"name\":\"Material\",\"parent\":null,\"parameters\":{",
        "\"base_color\":null,\"metallic\":null,\"roughness\":null,\"emissive_color\":null,",
        "\"emissive_strength\":null,\"normal_scale\":null,\"occlusion_strength\":null,",
        "\"unlit\":null,\"alpha_mode\":null,\"alpha_cutoff\":null},\"textures\":{",
        "\"base_color\":null,\"normal\":null,\"metallic_roughness\":null,",
        "\"occlusion\":null,\"emissive\":null}}"
    );
    assert_eq!(
        serde_json::to_vec(&MaterialPayload::default()).unwrap(),
        expected.as_bytes()
    );
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("legacy.mat");
    fs::write(&path, "schema='xor-material/12'\n").unwrap();
    let (bytes, dependencies) = MaterialImporter::new()
        .import(&path, &ImportOptions::default())
        .unwrap();
    assert_eq!(bytes, expected.as_bytes());
    assert!(dependencies.is_empty());
    {
        let payload = MaterialPayload {
            schema: MATERIAL_SCHEMA_V12.into(),
            ..Default::default()
        };
        let source = payload
            .to_source_string(AssetId::from_virtual_path)
            .unwrap();
        assert!(!source.contains("double_sided") && !source.contains("mask_coverage"));
        let decoded = MaterialPayload::from_source_str(&source).unwrap();
        assert_eq!(decoded.parameters.double_sided, None);
        assert_eq!(decoded.parameters.mask_coverage, None);
    }
}
