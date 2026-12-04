//! 正式Importer与原Cook缓存：三种作者入口归一程序，缓存产物不能伪造作者权威。
use super::*;
use crate::{
    ImportPipeline, MaterialGraph, MaterialGraphNode, MaterialGraphOperation,
    MaterialGraphOverride, MaterialGraphParameter, MaterialGraphSurfaceOutput, MaterialGraphValue,
    MaterialProgramArtifact, MaterialProgramSource, MATERIAL_SCHEMA_V12,
};
use std::{fs, sync::Arc};

const XSL: &str = "def material():\n    return surface(roughness=0.25, specular_factor=param(\"specular_factor\"), specular_color=param(\"specular_color\"), ior=param(\"ior\"))\n";
const WGSL: &str = "fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {var r=XorSurface();r.roughness=0.25;r.specular_factor=p.specular_factor;r.specular_color=p.specular_color;r.ior=p.ior;r.connected=452u;return r;}";

fn project() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("xsl-optics-asset-")
        .tempdir_in(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"))
        .unwrap()
}

fn pipeline(root: &Path) -> ImportPipeline {
    let mut pipeline = ImportPipeline::new().with_metadata_root(root).unwrap();
    pipeline.register_importer(Arc::new(MaterialImporter::new()));
    pipeline
}
fn graph(value: f32) -> MaterialGraphOverride {
    MaterialGraphOverride::Graph(Arc::new(MaterialGraph::new(
        vec![
            MaterialGraphNode {
                id: 0,
                operation: MaterialGraphOperation::Constant {
                    value: MaterialGraphValue::Scalar(value),
                },
            },
            MaterialGraphNode {
                id: 1,
                operation: MaterialGraphOperation::Parameter {
                    parameter: MaterialGraphParameter::SpecularFactor,
                },
            },
            MaterialGraphNode {
                id: 2,
                operation: MaterialGraphOperation::Parameter {
                    parameter: MaterialGraphParameter::SpecularColor,
                },
            },
            MaterialGraphNode {
                id: 3,
                operation: MaterialGraphOperation::Parameter {
                    parameter: MaterialGraphParameter::Ior,
                },
            },
        ],
        MaterialGraphSurfaceOutput {
            roughness: Some(0),
            specular_factor: Some(1),
            specular_color: Some(2),
            ior: Some(3),
            ..Default::default()
        },
    )))
}
fn author(kind: usize) -> MaterialPayload {
    let mut material = MaterialPayload {
        schema: MATERIAL_SCHEMA_V12.into(),
        ..Default::default()
    };
    match kind {
        0 => material.graph = Some(graph(0.25)),
        1 => {
            material.program = Some(MaterialProgramSource::Xsl {
                path: "paint.xsl".into(),
            })
        }
        _ => {
            material.program = Some(MaterialProgramSource::Wgsl {
                path: "paint.wgsl".into(),
                interface: Default::default(),
            })
        }
    }
    material
}
fn write(root: &Path, material: &MaterialPayload) -> std::path::PathBuf {
    fs::write(root.join("paint.xsl"), XSL).unwrap();
    fs::write(root.join("paint.wgsl"), WGSL).unwrap();
    let path = root.join("paint.xmt");
    fs::write(
        &path,
        material
            .to_source_string(AssetId::from_virtual_path)
            .unwrap(),
    )
    .unwrap();
    path
}

#[test]
fn v10_graph_xsl_and_wgsl_share_real_cold_warm_program_artifacts() {
    for kind in 0..3 {
        let dir = project();
        let material = author(kind);
        let path = write(dir.path(), &material);
        let original = fs::read(&path).unwrap();
        let cook = |pipeline: &ImportPipeline| {
            pipeline
                .cook_or_reuse_as(
                    AssetId::from_virtual_path("paint.xmt"),
                    &path,
                    &Default::default(),
                    "unified-program/1",
                    16 << 20,
                )
                .unwrap()
        };
        let cold_pipeline = pipeline(dir.path());
        let cold = cook(&cold_pipeline);
        assert_eq!(cold_pipeline.cook_artifact_cache_stats().producer_calls, 1);
        drop(cold_pipeline);
        let warm_pipeline = pipeline(dir.path());
        let warm = cook(&warm_pipeline);
        assert_eq!(warm_pipeline.cook_artifact_cache_stats().producer_calls, 0);
        assert_eq!(cold.data, warm.data);
        assert_eq!(cold.source_proof, warm.source_proof);
        let payload: MaterialPayload = serde_json::from_slice(&warm.data).unwrap();
        assert!(payload.graph.is_none());
        assert!(payload.artifact.is_some());
        let cooked_artifact = payload.program_artifact().unwrap();
        let artifact = cooked_artifact.surface().unwrap();
        let compiled = crate::compile_material_program(artifact, "paint.xmt").unwrap();
        assert!(compiled.matches_artifact(artifact));
        assert_eq!(compiled.as_wgsl().is_some(), kind != 0);
        assert_eq!(compiled.as_graph().is_some(), kind == 0);
        assert_eq!(
            warm.source_proof.unwrap().external.len(),
            usize::from(kind != 0)
        );
        assert!(warm.dependencies.is_empty(), "程序源不是GPU纹理依赖");
        assert_eq!(fs::read(&path).unwrap(), original);
    }
}

#[test]
fn v10_native_only_code_change_invalidates_warm_source_and_tampered_artifact_is_rejected() {
    let dir = project();
    let path = write(dir.path(), &author(2));
    let original = fs::read(&path).unwrap();
    let pipeline = pipeline(dir.path());
    let cook = || {
        pipeline
            .cook_or_reuse_as(
                AssetId::from_virtual_path("paint.xmt"),
                &path,
                &Default::default(),
                "unified-native/1",
                16 << 20,
            )
            .unwrap()
    };
    let cold = cook();
    let next = WGSL.replace("0.25", "0.75");
    fs::write(dir.path().join("paint.wgsl"), &next).unwrap();
    let changed = cook();
    assert_ne!(cold.data, changed.data);
    assert_eq!(
        cold.source_proof.as_ref().unwrap().main,
        changed.source_proof.as_ref().unwrap().main
    );
    assert_ne!(cold.source_proof, changed.source_proof);
    let mut forged: MaterialPayload = serde_json::from_slice(&changed.data).unwrap();
    forged.artifact = Some(
        MaterialProgramArtifact::Wgsl {
            abi: xor_xsl::native_wgsl::ABI_VERSION.into(),
            source: WGSL.into(),
            interface: Default::default(),
        }
        .into(),
    );
    assert!(MaterialImporter::new()
        .validate_cook_artifact_in_project(
            &serde_json::to_vec(&forged).unwrap(),
            &changed.dependencies,
            dir.path(),
            changed.source_proof.as_ref().unwrap(),
        )
        .is_err());
    fs::write(dir.path().join("paint.wgsl"), "fn material( {").unwrap();
    assert!(pipeline
        .cook_or_reuse_as(
            AssetId::from_virtual_path("paint.xmt"),
            &path,
            &Default::default(),
            "unified-native/1",
            16 << 20
        )
        .is_err());
    fs::write(dir.path().join("paint.wgsl"), &next).unwrap();
    assert_eq!(cook().data, changed.data);
    assert_eq!(fs::read(path).unwrap(), original);
}

#[test]
fn authored_artifact_double_authority_wrong_schema_and_abi_never_pass_the_reader() {
    let dir = project();
    let path = write(dir.path(), &author(2));
    let imported = MaterialImporter::new()
        .import_with_source_proof(&path, &Default::default(), Some(dir.path()))
        .unwrap();
    let cooked: MaterialPayload = serde_json::from_slice(&imported.data).unwrap();
    assert!(cooked.to_source_string(AssetId::from_virtual_path).is_err());
    assert!(MaterialPayload::from_source_str(&toml::to_string(&cooked).unwrap()).is_err());
    let mut native: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    native["payload"]["artifact"] = serde_json::to_value(&cooked.artifact).unwrap();
    assert!(MaterialPayload::from_source_str(&native.to_string()).is_err());
    let mut invalid = cooked.clone();
    invalid.graph = Some(graph(0.5));
    assert!(invalid.validate().is_err());
    invalid = cooked.clone();
    invalid.schema = "xor-material/9".into();
    assert!(invalid.validate().is_err());
    for abi in ["unknown", "xor-native-surface/3"] {
        invalid = cooked.clone();
        invalid.artifact = Some(
            MaterialProgramArtifact::Wgsl {
                abi: abi.into(),
                source: WGSL.into(),
                interface: Default::default(),
            }
            .into(),
        );
        assert!(invalid.validate().is_err());
    }
    for schema in ["xor-material/9", "xor-material/10"] {
        let mut invalid = author(2);
        invalid.schema = schema.into();
        assert!(invalid
            .to_source_string(AssetId::from_virtual_path)
            .is_err());
    }
    fs::write(dir.path().join("paint.wgsl"), " ".repeat(65_537)).unwrap();
    assert!(MaterialImporter::new()
        .import_with_source_proof(&path, &Default::default(), Some(dir.path()))
        .is_err());
}

#[test]
fn old_schema_is_rejected_and_disabled_does_not_become_inheritance() {
    let dir = project();
    let mut material = author(1);
    material.schema = "xor-material/9".into();
    assert!(material
        .to_source_string(AssetId::from_virtual_path)
        .is_err());
    material = author(0);
    material.graph = Some(MaterialGraphOverride::Disabled);
    let path = write(dir.path(), &material);
    let (bytes, _) = MaterialImporter::new()
        .import(&path, &Default::default())
        .unwrap();
    let cooked: MaterialPayload = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(cooked.graph, Some(MaterialGraphOverride::Disabled));
    assert!(cooked.program_artifact().is_none());
}
