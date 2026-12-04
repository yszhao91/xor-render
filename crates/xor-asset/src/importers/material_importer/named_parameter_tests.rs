//! 原Writer/同次源证明与Native接口配对；默认值变化不能被旧Cook或固定槽抹掉。
use super::*;
use crate::{AssetId, MaterialParameterPayload, MaterialProgramSource};
use std::{fs, sync::Arc};
use xor_xsl::{
    MaterialParameterDeclaration as Declaration, MaterialParameterInterface as Interface,
    MaterialParameterOverride as Operation, MaterialParameterOverrides as Overrides,
    MaterialParameterValue as Value,
};

fn interface(default: f32) -> Arc<Interface> {
    Arc::new(
        Interface::new(vec![
            Declaration::new("gain".into(), Value::F32(default)).unwrap()
        ])
        .unwrap(),
    )
}
fn material(default: f32) -> MaterialPayload {
    MaterialPayload {
        program: Some(MaterialProgramSource::Wgsl {
            path: "surface.wgsl".into(),
            interface: interface(default),
        }),
        parameters: MaterialParameterPayload {
            named: Overrides::new(vec![Operation::Set {
                name: "gain".into(),
                value: Value::F32(0.75),
            }])
            .unwrap(),
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn named_native_writer_and_same_source_capture_keep_interface_default_and_typed_overrides() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let path = root.join("surface.xmt");
    let payload = material(0.25);
    let source = payload
        .to_source_string(AssetId::from_virtual_path)
        .unwrap();
    let original: serde_json::Value = serde_json::from_str(&source).unwrap();
    assert_eq!(original["schema_version"], 4);
    assert_eq!(original["payload"]["schema"], "xor-material/12");
    let symbol = interface(0.25).get("gain").unwrap().native_symbol();
    fs::write(root.join("surface.wgsl"),format!(
        "fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{{var r=XorSurface();r.roughness={symbol}(p);r.connected=4u;return r;}}"
    )).unwrap();
    fs::write(&path, &source).unwrap();
    let importer = MaterialImporter::new();
    let first = importer
        .import_with_source_proof(&path, &Default::default(), Some(root))
        .unwrap();
    let cooked: MaterialPayload = serde_json::from_slice(&first.data).unwrap();
    let program = crate::compile_material_program(
        cooked.program_artifact().unwrap().surface().unwrap(),
        "surface.xmt",
    )
    .unwrap();
    assert_eq!(
        program.parameter_interface(),
        Some(interface(0.25).as_ref())
    );
    assert_eq!(cooked.parameters.named, payload.parameters.named);
    let mut edit = original.clone();
    edit["payload"]["program"]["interface"] = serde_json::to_value(interface(0.5)).unwrap();
    let saved = xor_document::prepare_source_save(
        xor_document::NativeKind::Material,
        &edit.to_string(),
        Some(&source),
    )
    .unwrap();
    let saved_doc: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(saved_doc["document_id"], original["document_id"]);
    assert_eq!(saved_doc["revision"], 1);
    fs::write(&path, saved).unwrap();
    let second = importer
        .import_with_source_proof(&path, &Default::default(), Some(root))
        .unwrap();
    assert_ne!(first.source_proof, second.source_proof);
    assert_eq!(
        first.source_proof.as_ref().unwrap().external,
        second.source_proof.as_ref().unwrap().external,
        "只改接口默认不改外源证明"
    );
    let second: MaterialPayload = serde_json::from_slice(&second.data).unwrap();
    let next = crate::compile_material_program(
        second.program_artifact().unwrap().surface().unwrap(),
        "surface.xmt",
    )
    .unwrap();
    assert_ne!(program.digest(), next.digest());
    assert_eq!(
        program.parameter_interface().unwrap().layout_digest(),
        next.parameter_interface().unwrap().layout_digest()
    );
}

#[test]
fn native_cooked_interface_and_author_declaration_cannot_disagree() {
    let mut material = material(0.25);
    material.artifact=Some(crate::MaterialProgramArtifact::Wgsl {
        abi:xor_xsl::native_wgsl::ABI_VERSION.into(),
        source:"fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{return XorSurface();}".into(),
        interface:interface(0.5),
    }.into());
    let error = material.validate_cooked_program().unwrap_err().to_string();
    assert!(
        error.contains("接口") && error.contains("不一致"),
        "{error}"
    );
}
