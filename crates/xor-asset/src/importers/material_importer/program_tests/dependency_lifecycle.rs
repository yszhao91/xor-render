//! 实际项目身份、同源Cook缓存及失败后原成功票据的回归。
use super::*;
use crate::{AssetIdentityStore, ImportResult};

fn cook(pipeline: &ImportPipeline, path: &Path) -> xor_base::XorResult<ImportResult> {
    pipeline.cook_or_reuse_as(
        AssetId::from_virtual_path(MATERIAL_PATH),
        path,
        &ImportOptions::default(),
        "xmt-dependency-lifecycle/1",
        16 << 20,
    )
}

#[test]
fn xmt_resolved_parent_replacement_advances_cook_revision_once() {
    const URI: &str = "Assets/Materials/Base.xmt";
    const OTHER: &str = "Assets/Materials/Other.xmt";
    const MOVED: &str = "Assets/Materials/Archive.xmt";
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    let mut identities = AssetIdentityStore::open(root).unwrap();
    let first_parent = identities.id_for(URI);
    let replacement_parent = identities.id_for(OTHER);
    assert_ne!(first_parent, replacement_parent);
    write(
        root,
        URI,
        "schema='xor-material/12'\nname='原父材质'\n[parameters]\nroughness=0.25\n",
    );
    write(
        root,
        OTHER,
        "schema='xor-material/12'\nname='替代父材质'\n[parameters]\nroughness=0.75\n",
    );
    // TOML当前合同以父URI为作者意图；项目原身份表提供当前解析结果。
    let source = format!(
        "schema='xor-material/12'\nname='子材质'\nparent='{URI}'\n[program]\nkind='xsl'\npath='{PROGRAM_PATH}'\n"
    );
    let path = write(root, MATERIAL_PATH, &source);
    write(root, PROGRAM_PATH, FIRST_PROGRAM);
    let first_pipeline = pipeline(root);
    let first = cook(&first_pipeline, &path).unwrap();
    assert_eq!(first.dependencies, vec![first_parent]);
    drop(first_pipeline);

    fs::rename(root.join(URI), root.join(MOVED)).unwrap();
    identities.move_path(URI, MOVED).unwrap();
    fs::rename(root.join(OTHER), root.join(URI)).unwrap();
    identities.move_path(OTHER, URI).unwrap();
    assert_eq!(identities.id_for(MOVED), first_parent);
    assert_eq!(identities.id_for(URI), replacement_parent);

    let reopened = pipeline(root);
    let replaced = cook(&reopened, &path).unwrap();
    assert_eq!(replaced.data, first.data);
    assert_eq!(replaced.source_proof, first.source_proof);
    assert_eq!(replaced.dependencies, vec![replacement_parent]);
    assert_eq!(replaced.version.get(), first.version.get() + 1);
    assert_eq!(reopened.cook_artifact_cache_stats().producer_calls, 1);
    drop(reopened);

    let warm = pipeline(root);
    let same = cook(&warm, &path).unwrap();
    assert_eq!(same.version, replaced.version);
    assert_eq!(same.dependencies, replaced.dependencies);
    assert_eq!(warm.cook_artifact_cache_stats().producer_calls, 0);
    assert_eq!(fs::read_to_string(&path).unwrap(), source);
}

#[test]
fn xmt_program_move_requires_current_author_uri_and_preserves_failed_receipt() {
    const MOVED: &str = "Assets/XSL/moved.xsl";
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    let id = AssetId::from_virtual_path(MATERIAL_PATH);
    let mut identities = AssetIdentityStore::open(root).unwrap();
    let source_id = identities.id_for(PROGRAM_PATH);
    let source = authored_material()
        .to_source_string(|uri| identities.id_for(uri))
        .unwrap();
    let path = write(root, MATERIAL_PATH, &source);
    write(root, PROGRAM_PATH, FIRST_PROGRAM);
    let pipeline = pipeline(root);
    let accepted = cook(&pipeline, &path).unwrap();
    let accepted_proof = accepted.source_proof.as_ref().unwrap();
    let metadata = root.join(".xor/import-metadata.json");
    let before = fs::read(&metadata).unwrap();

    fs::rename(root.join(PROGRAM_PATH), root.join(MOVED)).unwrap();
    assert_eq!(
        identities.move_path(PROGRAM_PATH, MOVED).unwrap(),
        source_id
    );
    assert_eq!(
        pipeline.stale_source_dependents(16 << 20).unwrap(),
        vec![id]
    );
    assert_eq!(pipeline.source_parents(PROGRAM_PATH).unwrap(), vec![id]);
    let failure = cook(&pipeline, &path).unwrap_err().to_string();
    assert!(failure.contains("来源文件不可定位"), "{failure}");
    assert_eq!(pipeline.get_version(&id), Some(accepted.version));
    assert_eq!(
        pipeline.stored_source_proof(&id, &path).unwrap().as_ref(),
        Some(accepted_proof)
    );
    assert_eq!(fs::read(&metadata).unwrap(), before);

    // 同一文档的编辑夹具只更新两处URI和修订；来源ID随真实移动保持。
    let mut doc: serde_json::Value = serde_json::from_str(&source).unwrap();
    let original_document_id = doc["document_id"].clone();
    let original_dependency_id = doc["dependencies"][0]["document_id"].clone();
    doc["payload"]["program"]["path"] = MOVED.into();
    doc["dependencies"][0]["uri"] = MOVED.into();
    doc["revision"] = (doc["revision"].as_u64().unwrap() + 1).into();
    fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
    let repaired = cook(&pipeline, &path).unwrap();
    assert_eq!(repaired.version.get(), accepted.version.get() + 1);
    let repaired_proof = repaired.source_proof.as_ref().unwrap();
    assert_eq!(repaired_proof.external[0].project_path, MOVED);
    assert_eq!(
        repaired_proof.external[0].sha256,
        accepted_proof.external[0].sha256
    );
    assert_eq!(pipeline.source_parents(MOVED).unwrap(), vec![id]);
    assert!(pipeline.source_parents(PROGRAM_PATH).unwrap().is_empty());
    assert!(pipeline
        .stale_source_dependents(16 << 20)
        .unwrap()
        .is_empty());
    assert_eq!(doc["document_id"], original_document_id);
    assert_eq!(
        doc["dependencies"][0]["document_id"],
        original_dependency_id
    );
}
