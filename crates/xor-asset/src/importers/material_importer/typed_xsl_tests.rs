//! 正式XMT→Python前端→同一WGSL程序→冷暖Cook，不把Native已有能力当Python完成。
use super::*;
use crate::{ImportPipeline, MaterialProgramArtifact, MaterialProgramSource, MATERIAL_SCHEMA_V12};
use std::{fs, sync::Arc};

const TYPED: &str = r#"# xsl-language: python
def accumulate(count: int) -> float:
    value = 0.0
    for index in range(count):
        if index == 1:
            continue
        value += float(index) * 0.1
    return value

def material():
    count = int(param("roughness") * 4.0)
    detail = accumulate(count)
    base = texture("base_color").rgb
    sheen = texture("sheen_roughness").r
    return surface(base_color=base * detail, roughness=sheen)
"#;

fn project() -> tempfile::TempDir {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    tempfile::Builder::new()
        .prefix("xsl-asset-acceptance-")
        .tempdir_in(examples)
        .unwrap()
}

fn author(root: &Path, source: &str) -> std::path::PathBuf {
    let payload = MaterialPayload {
        schema: MATERIAL_SCHEMA_V12.into(),
        name: "Typed Python XSL acceptance".into(),
        parameters: crate::MaterialParameterPayload {
            roughness: Some(0.75),
            ..Default::default()
        },
        program: Some(MaterialProgramSource::Xsl {
            path: "paint.xsl".into(),
        }),
        ..Default::default()
    };
    let path = root.join("paint.xmt");
    fs::write(
        &path,
        payload
            .to_source_string(AssetId::from_virtual_path)
            .unwrap(),
    )
    .unwrap();
    fs::write(root.join("paint.xsl"), source).unwrap();
    path
}

fn pipeline(root: &Path) -> ImportPipeline {
    let mut pipeline = ImportPipeline::new().with_metadata_root(root).unwrap();
    pipeline.register_importer(Arc::new(MaterialImporter::new()));
    pipeline
}

#[test]
fn typed_python_keeps_real_helper_loop_texture_contract_and_same_xmt_cold_warm() {
    let project = project();
    let root = project.path();
    let path = author(root, TYPED);
    let original = fs::read(&path).unwrap();
    let cold_pipeline = pipeline(root);
    let cook = |pipeline: &ImportPipeline| {
        pipeline
            .cook_or_reuse_as(
                AssetId::from_virtual_path("paint.xmt"),
                &path,
                &Default::default(),
                "typed-python/1",
                16 << 20,
            )
            .unwrap()
    };
    let cold = cook(&cold_pipeline);
    assert_eq!(cold_pipeline.cook_artifact_cache_stats().producer_calls, 1);
    drop(cold_pipeline);
    let warm_pipeline = pipeline(root);
    let warm = cook(&warm_pipeline);
    assert_eq!(warm_pipeline.cook_artifact_cache_stats().producer_calls, 0);
    assert_eq!(cold.data, warm.data);
    assert_eq!(cold.source_proof, warm.source_proof);
    let payload: MaterialPayload = serde_json::from_slice(&warm.data).unwrap();
    assert_eq!(payload.parameters.roughness, Some(0.75));
    assert_eq!(
        payload.program,
        Some(MaterialProgramSource::Xsl {
            path: "paint.xsl".into()
        })
    );
    let cooked_artifact = payload.program_artifact().unwrap();
    let artifact = cooked_artifact.surface().unwrap();
    assert!(matches!(artifact, MaterialProgramArtifact::Wgsl { .. }));
    let compiled = crate::compile_material_program(artifact, "paint.xmt").unwrap();
    let module = compiled.as_wgsl().expect("Python必须保留真实函数与循环IR");
    assert!(module.reflection().has_loops);
    assert!(module.reflection().function_count >= 2);
    // 独立按目录序号核对首/末槽，避免默认采样类型桩丢失真实资源依赖。
    assert_eq!(compiled.texture_mask(), 1 | (1 << 14));
    let proof = warm.source_proof.unwrap();
    assert_eq!(proof.external.len(), 1);
    assert_eq!(proof.external[0].project_path, "paint.xsl");
    assert_eq!(proof.external[0].bytes, TYPED.len() as u64);
    assert!(
        warm.dependencies.is_empty(),
        "着色源码不是运行时纹理资产身份"
    );
    assert_eq!(fs::read(path).unwrap(), original);
}

#[test]
fn bad_python_keeps_previous_cook_and_restoration_reuses_identical_typed_program() {
    let project = project();
    let root = project.path();
    let path = author(root, TYPED);
    let pipeline = pipeline(root);
    let cook = || {
        pipeline.cook_or_reuse_as(
            AssetId::from_virtual_path("paint.xmt"),
            &path,
            &Default::default(),
            "typed-python-recovery/1",
            16 << 20,
        )
    };
    let valid = cook().unwrap();
    let original_material = fs::read(&path).unwrap();
    let broken = "def material():\n    return missing_shader_function()\n";
    fs::write(root.join("paint.xsl"), broken).unwrap();
    let error = cook().unwrap_err().to_string();
    assert!(
        error.contains("paint.xsl"),
        "必须保留Python作者来源：{error}"
    );
    assert!(error.contains("未知函数"), "必须报告真实坏码原因：{error}");
    assert_eq!(fs::read(&path).unwrap(), original_material);
    fs::write(root.join("paint.xsl"), TYPED).unwrap();
    assert_eq!(cook().unwrap().data, valid.data);
}

#[test]
fn xsl_graph_cook_is_retired_and_declared_uninstalled_language_is_not_python() {
    let project = project();
    let root = project.path();
    let path = author(root, "def material():\n    return surface()\n");
    let imported = MaterialImporter::new()
        .import_with_source_proof(&path, &Default::default(), Some(root))
        .unwrap();
    let mut payload: MaterialPayload = serde_json::from_slice(&imported.data).unwrap();
    payload.artifact = Some(
        MaterialProgramArtifact::Graph {
            graph: Arc::new(crate::MaterialGraph::new(vec![], Default::default())),
        }
        .into(),
    );
    assert!(
        payload.validate_cooked_program().is_err(),
        "不再保留Python到旧DAG的兼容旁路"
    );
    for language in ["rust", "typescript"] {
        fs::write(
            root.join("paint.xsl"),
            format!("# xsl-language: {language}\ndef material():\n    return surface()\n"),
        )
        .unwrap();
        let error = MaterialImporter::new()
            .import_with_source_proof(&path, &Default::default(), Some(root))
            .unwrap_err()
            .to_string();
        assert!(error.contains("前端尚未安装"), "{error}");
    }
}
