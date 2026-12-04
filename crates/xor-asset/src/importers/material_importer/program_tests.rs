//! 通过真实材质导入与 Cook 验证 XMT 作者和 XSL 程序的边界。
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use super::{AssetId, AssetImporter, ImportOptions, MaterialImporter, MaterialPayload};
use crate::{
    ImportPipeline, ImportedSourceDependency, MaterialGraph, MaterialGraphOverride,
    MaterialParameterPayload, MaterialProgramSource, MATERIAL_SCHEMA_V12,
};

const MATERIAL_PATH: &str = "Assets/Materials/Bound.xmt";
const PROGRAM_PATH: &str = "Assets/XSL/paint.xsl";
const FIRST_PROGRAM: &str = "def material():\n    return surface(base_color=vec3(0.2, 0.4, 0.6))\n";
const NEXT_PROGRAM: &str = "def material():\n    return surface(base_color=vec3(0.6, 0.4, 0.2))\n";

mod dependency_lifecycle;

fn authored_material() -> MaterialPayload {
    MaterialPayload {
        schema: MATERIAL_SCHEMA_V12.into(),
        name: "XMT Paint".into(),
        parameters: MaterialParameterPayload {
            base_color: Some([0.8, 0.2, 0.1, 1.0]),
            roughness: Some(0.45),
            metallic: Some(0.1),
            ..Default::default()
        },
        program: Some(MaterialProgramSource::Xsl {
            path: PROGRAM_PATH.into(),
        }),
        ..Default::default()
    }
}

fn write(root: &Path, relative: &str, content: &str) -> PathBuf {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, content).unwrap();
    path
}

fn artifact(payload: &MaterialPayload) -> &crate::MaterialProgramArtifact {
    let Some(program @ crate::MaterialProgramArtifact::Wgsl { .. }) = payload
        .artifact
        .as_ref()
        .and_then(crate::MaterialCookArtifact::surface)
    else {
        panic!("Python导入未生成同一typed WGSL程序产物");
    };
    program
}

fn pipeline(root: &Path) -> ImportPipeline {
    let mut pipeline = ImportPipeline::new().with_metadata_root(root).unwrap();
    pipeline.register_importer(Arc::new(MaterialImporter::new()));
    pipeline
}

#[test]
fn xmt_owns_parameters_and_import_proves_the_bound_program() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    let authored = authored_material();
    let source = authored
        .to_source_string(AssetId::from_virtual_path)
        .unwrap();
    let material_path = write(root, MATERIAL_PATH, &source);
    let program_path = write(root, PROGRAM_PATH, FIRST_PROGRAM);
    let importer = MaterialImporter::new();
    let options = ImportOptions::default();
    let imported = importer
        .import_with_source_proof(&material_path, &options, Some(root))
        .unwrap();
    let payload: MaterialPayload = serde_json::from_slice(&imported.data).unwrap();
    assert_eq!(payload.name, authored.name);
    assert_eq!(payload.parameters, authored.parameters);
    assert_eq!(
        artifact(&payload),
        &xor_xsl::compile_xsl(FIRST_PROGRAM, PROGRAM_PATH)
            .unwrap()
            .artifact()
    );
    let proof = imported.source_proof.unwrap();
    assert_eq!(
        proof.main,
        ImportedSourceDependency::from_bytes(root, &material_path, source.as_bytes()).unwrap()
    );
    assert_eq!(
        proof.external,
        vec![
            ImportedSourceDependency::from_bytes(root, &program_path, FIRST_PROGRAM.as_bytes())
                .unwrap()
        ]
    );

    // 同一份合法程序只有被 XMT 引用时才可参与材质导入。
    assert!(!importer.extensions().contains(&"xsl"));
    assert!(importer
        .import_with_source_proof(&program_path, &options, Some(root))
        .is_err());
    fs::write(
        &program_path,
        format!("PARAMETERS = {{\"roughness\": 0.12}}\n{FIRST_PROGRAM}"),
    )
    .unwrap();
    let error = importer
        .import_with_source_proof(&material_path, &options, Some(root))
        .unwrap_err();
    assert!(error.to_string().contains("材质参数与资源绑定归.xmt"));
}

#[test]
fn changing_only_bound_xsl_invalidates_warm_cook_and_rebuilds_typed_program() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    let source = authored_material()
        .to_source_string(AssetId::from_virtual_path)
        .unwrap();
    let material_path = write(root, MATERIAL_PATH, &source);
    let program_path = write(root, PROGRAM_PATH, FIRST_PROGRAM);
    let id = AssetId::from_virtual_path(MATERIAL_PATH);
    let options = ImportOptions::default();
    let cold_pipeline = pipeline(root);
    let cook = |pipeline: &ImportPipeline| {
        pipeline
            .cook_or_reuse_as(id, &material_path, &options, "bound-xsl/1", 16 << 20)
            .unwrap()
    };
    let cold = cook(&cold_pipeline);
    assert_eq!(cold_pipeline.cook_artifact_cache_stats().producer_calls, 1);
    drop(cold_pipeline);

    let warm_pipeline = pipeline(root);
    let warm = cook(&warm_pipeline);
    assert_eq!(warm.data, cold.data);
    assert_eq!(warm.version, cold.version);
    assert_eq!(warm.source_proof, cold.source_proof);
    assert_eq!(warm_pipeline.cook_artifact_cache_stats().producer_calls, 0);

    // 两份程序等长，且 XMT 字节完全相同，不能仅按主源尺寸判断命中。
    assert_eq!(FIRST_PROGRAM.len(), NEXT_PROGRAM.len());
    fs::write(&program_path, NEXT_PROGRAM).unwrap();
    let rebuilt = cook(&warm_pipeline);
    assert_eq!(warm_pipeline.cook_artifact_cache_stats().producer_calls, 1);
    assert_eq!(fs::read_to_string(&material_path).unwrap(), source);
    assert_eq!(rebuilt.version.get(), cold.version.get() + 1);
    let before: MaterialPayload = serde_json::from_slice(&cold.data).unwrap();
    let after: MaterialPayload = serde_json::from_slice(&rebuilt.data).unwrap();
    assert_ne!(artifact(&before), artifact(&after));
    assert_eq!(before.parameters, after.parameters);
    let before = cold.source_proof.unwrap();
    let after = rebuilt.source_proof.unwrap();
    assert_eq!(before.main, after.main);
    assert_ne!(before.external, after.external);
    assert_eq!(
        after.external,
        vec![
            ImportedSourceDependency::from_bytes(root, &program_path, NEXT_PROGRAM.as_bytes())
                .unwrap()
        ]
    );
}

#[test]
fn xmt_rejects_inline_graph_with_program_and_outside_program() {
    let container = tempfile::tempdir().unwrap();
    let root = container.path().join("project");
    write(&root, PROGRAM_PATH, FIRST_PROGRAM);
    write(container.path(), "outside.xsl", FIRST_PROGRAM);
    let source = authored_material()
        .to_source_string(AssetId::from_virtual_path)
        .unwrap();
    let path = write(&root, MATERIAL_PATH, &source);
    let importer = MaterialImporter::new();
    let options = ImportOptions::default();
    let valid = importer
        .import_with_source_proof(&path, &options, Some(&root))
        .unwrap();
    let valid: MaterialPayload = serde_json::from_slice(&valid.data).unwrap();
    let _ = artifact(&valid);
    let mut escaped: serde_json::Value = serde_json::from_str(&source).unwrap();
    let mut conflict = escaped.clone();
    conflict["payload"]["graph"] = serde_json::to_value(MaterialGraphOverride::Graph(Arc::new(
        MaterialGraph::new(vec![], crate::MaterialGraphSurfaceOutput::default()),
    )))
    .unwrap();

    // 旁边项目外确有可编译的同名源，失败必须来自路径准入。
    let outside = "../outside.xsl";
    escaped["payload"]["program"] = serde_json::to_value(MaterialProgramSource::Xsl {
        path: outside.into(),
    })
    .unwrap();
    for dep in escaped["dependencies"].as_array_mut().unwrap() {
        if dep["uri"] == PROGRAM_PATH {
            dep["uri"] = outside.into();
            dep["document_id"] = format!(
                "asset:{:016x}",
                AssetId::from_virtual_path(outside).as_u64()
            )
            .into();
        }
    }
    for invalid in [conflict, escaped] {
        let path = write(&root, MATERIAL_PATH, &invalid.to_string());
        assert!(importer
            .import_with_source_proof(&path, &options, Some(&root))
            .is_err());
    }
}

#[test]
fn persistent_xsl_paint_is_a_real_xmt_with_project_relative_program() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/mixed-workbench")
        .canonicalize()
        .unwrap();
    let path = root.join("Assets/Materials/XslPaint.xmt");
    let author = MaterialPayload::from_source_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(
        author.program,
        Some(MaterialProgramSource::Xsl {
            path: PROGRAM_PATH.into(),
        })
    );
    let imported = MaterialImporter::new()
        .import_with_source_proof(&path, &ImportOptions::default(), Some(&root))
        .unwrap();
    let material: MaterialPayload = serde_json::from_slice(&imported.data).unwrap();
    assert_eq!(material.parameters.roughness, Some(0.45));
    let _ = artifact(&material);
    let script = root.join(PROGRAM_PATH);
    assert_eq!(
        imported.source_proof.unwrap().external,
        vec![
            ImportedSourceDependency::from_bytes(&root, &script, &fs::read(&script).unwrap())
                .unwrap()
        ]
    );
}

#[test]
fn program_identity_change_has_identical_cold_and_warm_rejection() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    let source = authored_material()
        .to_source_string(AssetId::from_virtual_path)
        .unwrap();
    let path = write(root, MATERIAL_PATH, &source);
    write(root, PROGRAM_PATH, FIRST_PROGRAM);
    let options = ImportOptions::default();
    let id = AssetId::from_virtual_path(MATERIAL_PATH);
    let cold = pipeline(root);
    cold.cook_or_reuse_as(id, &path, &options, "program-identity", 16 << 20)
        .unwrap();
    drop(cold);
    let mut identities = crate::AssetIdentityStore::open(root).unwrap();
    identities
        .move_path("Assets/XSL/old.xsl", PROGRAM_PATH)
        .unwrap();
    let warm = pipeline(root);
    assert!(warm
        .cook_or_reuse_as(id, &path, &options, "program-identity", 16 << 20)
        .is_err());
    assert!(MaterialImporter::new()
        .import_with_source_proof(&path, &options, Some(root))
        .is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), source);
}

mod budget;
