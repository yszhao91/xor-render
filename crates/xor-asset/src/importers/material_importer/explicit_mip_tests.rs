//! 显式mip操作必须经过原XMT/有界外源捕获和冷暖Cook，代码变化由同一proof失效。
use super::*;
use crate::{ImportPipeline, MaterialProgramSource};
use std::{fs, sync::Arc};
use xor_xsl::native_wgsl::NativeWgslTextureOperation as Operation;

const SOURCE: &str = r#"# xsl-language: python
def material():
    size = texture_size("base_color", 0)
    levels = texture_levels("base_color")
    loaded = texture_load_checked("base_color", ivec2(0, 0), 0)
    filtered = texture_lod("base_color", vec2(0.125, 0.25), 1.5)
    gradient = texture_grad("base_color", vec2(0.125, 0.25), vec2(0.01, 0.0), vec2(0.0, 0.01))
    rough = float(size.x) / (float(levels) + 1.0) if loaded.valid else 0.75
    return surface(base_color=loaded.value.rgb + filtered.rgb + gradient.rgb, roughness=rough)
"#;

fn project() -> tempfile::TempDir {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    tempfile::Builder::new()
        .prefix("xsl-mip-asset-")
        .tempdir_in(examples)
        .unwrap()
}

fn write_author(root: &Path) -> std::path::PathBuf {
    let path = root.join("surface.xmt");
    let material = MaterialPayload {
        program: Some(MaterialProgramSource::Xsl {
            path: "surface.xsl".into(),
        }),
        ..Default::default()
    };
    fs::write(
        &path,
        material
            .to_source_string(AssetId::from_virtual_path)
            .unwrap(),
    )
    .unwrap();
    fs::write(root.join("surface.xsl"), SOURCE).unwrap();
    path
}

fn pipeline(root: &Path) -> ImportPipeline {
    let mut pipeline = ImportPipeline::new().with_metadata_root(root).unwrap();
    pipeline.register_importer(Arc::new(MaterialImporter::new()));
    pipeline
}

fn cook(pipeline: &ImportPipeline, path: &Path) -> crate::ImportResult {
    pipeline
        .cook_or_reuse_as(
            AssetId::from_virtual_path("surface.xmt"),
            path,
            &Default::default(),
            "explicit-source-mips/1",
            16 << 20,
        )
        .unwrap()
}

fn program(data: &[u8]) -> Arc<crate::CompiledMaterialProgram> {
    let material: MaterialPayload = serde_json::from_slice(data).unwrap();
    crate::compile_material_program(
        material.program_artifact().unwrap().surface().unwrap(),
        "surface.xmt",
    )
    .unwrap()
}

#[test]
fn explicit_mip_operations_keep_one_slot_and_real_emission_through_cold_warm_cook() {
    let project = project();
    let root = project.path();
    let path = write_author(root);
    let original = fs::read(&path).unwrap();
    let cold_pipeline = pipeline(root);
    let cold = cook(&cold_pipeline, &path);
    assert_eq!(cold_pipeline.cook_artifact_cache_stats().producer_calls, 1);
    drop(cold_pipeline);
    let warm_pipeline = pipeline(root);
    let warm = cook(&warm_pipeline, &path);
    assert_eq!(warm_pipeline.cook_artifact_cache_stats().producer_calls, 0);
    assert_eq!(cold.data, warm.data);
    assert_eq!(cold.source_proof, warm.source_proof);
    let compiled = program(&warm.data);
    assert_eq!(compiled.texture_mask(), 1);
    let module = compiled.as_wgsl().unwrap();
    assert_eq!(module.reflection().default_uv_mask, 0);
    assert_eq!(module.reflection().static_sample_expressions, 3);
    for expected in [
        Operation::SampleGrad,
        Operation::SampleLod,
        Operation::LoadChecked,
        Operation::Size,
        Operation::Levels,
    ] {
        assert_eq!(
            module
                .emission()
                .expect("已有显式mip样例应保持可导出WGSL")
                .imports
                .iter()
                .filter(|import| import.operation == expected)
                .count(),
            1,
            "同槽不同操作须分别链接，不能仅按slot去重：{expected:?}"
        );
    }
    let proof = warm.source_proof.unwrap();
    assert_eq!(proof.external.len(), 1);
    assert_eq!(proof.external[0].project_path, "surface.xsl");
    assert_eq!(proof.external[0].bytes, SOURCE.len() as u64);
    assert_eq!(fs::read(path).unwrap(), original);
}

#[test]
fn explicit_mip_code_only_edit_invalidates_original_proof_and_recovers_previous_bytes() {
    let project = project();
    let root = project.path();
    let path = write_author(root);
    let original = fs::read(&path).unwrap();
    let pipeline = pipeline(root);
    let first = cook(&pipeline, &path);
    let first_program = program(&first.data);
    let edited = SOURCE.replace(", 1.5)", ", 2.0)");
    assert_ne!(edited, SOURCE);
    fs::write(root.join("surface.xsl"), &edited).unwrap();
    let next = cook(&pipeline, &path);
    assert_ne!(first.source_proof, next.source_proof);
    assert_ne!(first_program.digest(), program(&next.data).digest());
    assert_eq!(fs::read(&path).unwrap(), original);
    let invalid = edited.replace(
        "texture_levels(\"base_color\")",
        "texture_levels(\"unknown_slot\")",
    );
    assert_ne!(invalid, edited);
    fs::write(root.join("surface.xsl"), invalid).unwrap();
    let error = pipeline
        .cook_or_reuse_as(
            AssetId::from_virtual_path("surface.xmt"),
            &path,
            &Default::default(),
            "explicit-source-mips/1",
            16 << 20,
        )
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("surface.xsl") && error.contains("纹理"),
        "{error}"
    );
    assert_eq!(fs::read(&path).unwrap(), original);
    fs::write(root.join("surface.xsl"), edited).unwrap();
    let restored = cook(&pipeline, &path);
    assert_eq!(restored.data, next.data);
    assert_eq!(restored.source_proof, next.source_proof);
}
