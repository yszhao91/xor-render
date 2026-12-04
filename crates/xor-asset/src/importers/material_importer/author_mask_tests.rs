//! 原XMT Reader/Importer自动选择Mask ABI；同一离源Cook与Proof保原作者身份。
use super::*;
use crate::{MaterialCookArtifact, MaterialProgramArtifact};
use std::fs;
const NATIVE: &str = "fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{var r=XorSurface();r.roughness=p.roughness;r.connected=4u;return r;}";
const MASK: &str = "fn material_mask(uv:vec2<f32>)->f32{return step(0.5,uv.x);}";
const PYTHON: &str = "def material():\n    return surface(roughness=0.5)\n";
const PYTHON_MASK: &str = "\ndef material_mask():\n    return 0.25\n";
#[test]
fn original_importer_derives_mask_abi_for_native_and_python_without_xmt_abi_flags() {
    for (kind, extension, surface, mask) in [
        ("wgsl", "wgsl", NATIVE, MASK),
        ("xsl", "xsl", PYTHON, PYTHON_MASK),
    ] {
        for has_mask in [false, true] {
            let root = tempfile::tempdir().unwrap();
            let program_path = format!("program.{extension}");
            let source = if has_mask {
                format!("{surface}\n{mask}")
            } else {
                surface.into()
            };
            fs::write(root.path().join(&program_path), &source).unwrap();
            let xmt = format!(
                "schema='xor-material/12'\nname='Mask作者'\n[program]\nkind='{kind}'\npath='{program_path}'\n"
            );
            let path = root.path().join("material.xmt");
            fs::write(&path, &xmt).unwrap();
            let imported = MaterialImporter::new()
                .import_with_source_proof(&path, &ImportOptions::default(), Some(root.path()))
                .unwrap();
            let proof = imported.source_proof.unwrap();
            assert_eq!(proof.external.len(), 1);
            assert_eq!(proof.external[0].project_path, program_path);
            assert_eq!(proof.external[0].bytes, source.len() as u64);
            let payload: MaterialPayload = serde_json::from_slice(&imported.data).unwrap();
            let Some(MaterialCookArtifact::Surface {
                artifact: MaterialProgramArtifact::Wgsl { abi, .. },
            }) = &payload.artifact
            else {
                panic!("缺原同源Native产物");
            };
            assert_eq!(
                abi,
                if has_mask {
                    xor_xsl::native_wgsl::MASK_ABI_VERSION
                } else {
                    xor_xsl::native_wgsl::ABI_VERSION
                }
            );
            fs::remove_file(root.path().join(&program_path)).unwrap();
            fs::remove_file(&path).unwrap();
            let cold: MaterialPayload =
                serde_json::from_slice(&serde_json::to_vec(&payload).unwrap()).unwrap();
            let ready = cold
                .compile_ready_program("only-cooked.xmt", None)
                .unwrap()
                .unwrap();
            let compiled = ready.surface().unwrap();
            assert!(ready.matches_artifact(cold.artifact.as_ref().unwrap()));
            assert_eq!(compiled.as_wgsl().unwrap().mask().is_some(), has_mask);
        }
    }
}
#[test]
fn malformed_optional_mask_rejects_native_import_without_hiding_it_as_absent() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("material.xmt");
    fs::write(
        &path,
        "schema='xor-material/12'\n[program]\nkind='wgsl'\npath='program.wgsl'\n",
    )
    .unwrap();
    fs::write(
        root.path().join("program.wgsl"),
        format!("{NATIVE}\nfn material_mask(uv:vec3<f32>)->f32{{return uv.x;}}"),
    )
    .unwrap();
    let error = MaterialImporter::new()
        .import_with_source_proof(&path, &ImportOptions::default(), Some(root.path()))
        .unwrap_err()
        .to_string();
    assert!(error.contains("mask") || error.contains("Mask"), "{error}");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "schema='xor-material/12'\n[program]\nkind='wgsl'\npath='program.wgsl'\n"
    );
}
