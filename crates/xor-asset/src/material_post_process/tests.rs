use super::*;
use crate::{AssetId, MaterialDomain, MaterialPayload, MaterialProgramSource};
use std::{fs, sync::Arc};

const SOURCE: &str = include_str!("tests/post.wgsl");
fn author() -> MaterialPayload {
    MaterialPayload {
        domain: MaterialDomain::PostProcess,
        program: Some(MaterialProgramSource::Module {
            path: "Assets/post.wgsl".into(),
            vertex_entry: "vs".into(),
            fragment_entry: "fs".into(),
            target_naga_bits: 0,
        }),
        ..Default::default()
    }
}
#[test]
fn one_material_cook_has_real_parent_and_external_proof_and_reloads_without_source() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("Assets")).unwrap();
    fs::write(root.path().join("Assets/post.wgsl"), SOURCE).unwrap();
    let source = author()
        .to_source_string(AssetId::from_virtual_path)
        .unwrap();
    let path = root.path().join("Assets/post.xmt");
    fs::write(&path, source).unwrap();
    let mut pipeline = crate::ImportPipeline::new()
        .with_metadata_root(root.path())
        .unwrap();
    pipeline.register_importer(Arc::new(crate::MaterialImporter::new()));
    let output = pipeline.import(&path, &Default::default()).unwrap();
    let proof = output.source_proof.as_ref().unwrap();
    assert_eq!(proof.main.project_path, "Assets/post.xmt");
    assert_eq!(proof.external.len(), 1);
    assert_eq!(proof.external[0].project_path, "Assets/post.wgsl");
    let payload: MaterialPayload = serde_json::from_slice(&output.data).unwrap();
    assert_eq!(payload.domain, MaterialDomain::PostProcess);
    let ready = payload
        .compile_ready_program(
            "Assets/post.xmt",
            Some((output.asset_id, output.version, proof)),
        )
        .unwrap()
        .unwrap();
    assert!(ready.surface().is_none());
    let program = ready.post_process().unwrap();
    assert_eq!(program.module().report().source_proof(), proof);
    assert!(program.module().wgsl().contains("@fragment"));
    // 独立Module发布身份没有被本用途偷偷放宽。
    assert!(program.module().to_published_bytes().is_err());
    let bytes = program.to_package_bytes().unwrap();
    fs::remove_dir_all(root.path().join("Assets")).unwrap();
    let restored = PostProcessMaterialProgram::from_package_bytes(&bytes).unwrap();
    assert_eq!(&restored, program.as_ref());
    assert_eq!(restored.digest(), ready.digest());
}
#[test]
fn author_domain_and_source_fields_are_not_interchangeable() {
    let mut a = author();
    a.validate().unwrap();
    a.parent = Some("Assets/base.xmt".into());
    assert!(a.validate().unwrap_err().to_string().contains("父实例"));
    a.parent = None;
    a.parameters.roughness = Some(0.5);
    assert!(a.validate().is_err());
    a.parameters = Default::default();
    a.domain = MaterialDomain::Surface;
    assert!(a.validate().unwrap_err().to_string().contains("Surface"));
    a.domain = MaterialDomain::PostProcess;
    a.program = Some(MaterialProgramSource::Xsl {
        path: "Assets/post.xsl".into(),
    });
    assert!(a.validate().unwrap_err().to_string().contains("Module"));
}
#[test]
fn wrong_stage_and_resource_are_rejected_by_same_module_reflection() {
    assert!(
        PostProcessMaterialArtifact::capture(SOURCE, "Assets/post.wgsl", "fs", "vs", 0).is_err()
    );
    let wrong = SOURCE.replace("@binding(1)", "@binding(7)");
    let err = PostProcessMaterialArtifact::capture(&wrong, "Assets/post.wgsl", "vs", "fs", 0)
        .unwrap_err();
    assert!(err.to_string().contains("Color0/Depth1"));
}

#[test]
fn python_and_native_select_the_same_closed_graphics_interface() {
    let python = PostProcessMaterialArtifact::capture(
        include_str!("tests/post.xsl"),
        "Assets/post.xsl",
        "vs",
        "fs",
        0,
    )
    .unwrap();
    let native =
        PostProcessMaterialArtifact::capture(SOURCE, "Assets/post.wgsl", "vs", "fs", 0).unwrap();
    assert_eq!(python.vertex_entry, native.vertex_entry);
    assert_eq!(python.fragment_entry, native.fragment_entry);
}
