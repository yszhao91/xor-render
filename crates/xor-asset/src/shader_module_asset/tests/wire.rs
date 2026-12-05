use super::*;
use crate::{importers::shader_module::ShaderModuleImporter, AssetImporter};

#[test]
fn forged_valid_module_cannot_replace_real_source_proof() {
    let temp = tempfile::TempDir::new().unwrap();
    let path = temp.path().join("kernel.wgsl");
    fs::write(&path, NATIVE).unwrap();
    let importer = ShaderModuleImporter::new(request("kernel.wgsl"), &path).unwrap();
    let output = importer
        .import_with_source_proof(&path, &importer.options(), Some(temp.path()))
        .unwrap();
    let proof = output.source_proof.unwrap();
    let fake_source = NATIVE.replace("7u", "9u");
    let fake = xor_xsl::shader_module::compile_shader_module(
        &fake_source,
        "kernel.wgsl",
        &Default::default(),
    )
    .unwrap();
    let forged = super::super::wire::encode(ShaderModuleLanguage::Wgsl, &fake).unwrap();
    assert!(importer.validate_cook_artifact(&forged, &[]).is_ok());
    assert!(importer
        .validate_cook_artifact_in_project(&forged, &[], temp.path(), &proof)
        .is_err());
    assert!(importer
        .validate_cook_artifact_in_project(
            &output.data,
            &[AssetId::from_virtual_path("invented")],
            temp.path(),
            &proof
        )
        .is_err());
    assert!(importer
        .validate_cook_artifact_in_project(&output.data, &[], temp.path(), &proof)
        .is_ok());
}

#[test]
fn wire_rejects_bad_version_target_compiler_lengths_and_wrong_language() {
    let temp = tempfile::TempDir::new().unwrap();
    let path = temp.path().join("kernel.wgsl");
    fs::write(&path, NATIVE).unwrap();
    let importer = ShaderModuleImporter::new(request("kernel.wgsl"), &path).unwrap();
    let mut wrong_purpose = importer.options();
    wrong_purpose
        .metadata
        .insert("xor.shader.purpose".into(), "surface".into());
    assert!(importer.import(&path, &wrong_purpose).is_err());
    let (bytes, _) = importer.import(&path, &importer.options()).unwrap();
    for (index, value) in [(7, b'0'), (8, 0), (16, 0x80), (17, 0), (81, 0)] {
        let mut corrupt = bytes.clone();
        // 明确改变字段，即使原哈希首字节刚好为0也不会成为空负控。
        corrupt[index] = if corrupt[index] == value {
            value ^ 1
        } else {
            value
        };
        assert!(
            importer.validate_cook_artifact(&corrupt, &[]).is_err(),
            "offset {index}"
        );
    }
    assert!(importer.validate_cook_artifact(&bytes[..84], &[]).is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(importer.validate_cook_artifact(&extra, &[]).is_err());
    assert!(importer
        .validate_cook_artifact(
            &vec![0; super::super::wire::MAX_WIRE_BYTES as usize + 1],
            &[]
        )
        .is_err());
}
