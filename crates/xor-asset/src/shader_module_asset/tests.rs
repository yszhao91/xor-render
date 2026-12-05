use super::*;
use crate::{AssetId, ImportPipeline};
use std::{fs, path::Path};
use xor_xsl::shader_module::{ShaderModuleLimits, ShaderModuleStage, ShaderModuleTarget};
mod cache;
mod rejection;
mod wire;

const NATIVE: &str = "@group(0) @binding(0) var<storage,read_write> data:array<u32>;\n@compute @workgroup_size(8) fn main(@builtin(global_invocation_id) id:vec3<u32>) { data[id.x] = id.x + 7u; }";
const PYTHON: &str = include_str!("../../../xor-xsl/src/python/lowering/tests/module/kernel.xsl");

fn request(name: &str) -> ModuleCompileRequest {
    ModuleCompileRequest {
        asset_id: AssetId::from_virtual_path(name),
        target: ShaderModuleTarget::baseline(),
        limits: ShaderModuleLimits::default(),
    }
}
fn pipeline(root: &Path) -> ImportPipeline {
    ImportPipeline::new().with_metadata_root(root).unwrap()
}

#[test]
fn python_and_native_use_real_proof_and_bounded_reflection_without_registration() {
    let temp = tempfile::TempDir::new().unwrap();
    let p = pipeline(temp.path());
    for (name, source, language, entry) in [
        (
            "kernel.xsl",
            PYTHON,
            ShaderModuleLanguage::Python,
            "reverse_words",
        ),
        ("kernel.wgsl", NATIVE, ShaderModuleLanguage::Wgsl, "main"),
    ] {
        let path = temp.path().join(name);
        fs::write(&path, source).unwrap();
        assert!(!p.supports(&path));
        let report = p.check_shader_module(&path, &request(name)).unwrap();
        assert_eq!(report.asset_id(), request(name).asset_id);
        assert_eq!(report.version().get(), 1);
        assert_eq!(report.language(), language);
        assert_eq!(report.target(), ShaderModuleTarget::baseline());
        assert_eq!(report.source_proof().main.project_path, name);
        assert_eq!(report.source_proof().main.bytes, source.len() as u64);
        assert_eq!(report.source_proof().main.sha256, {
            use sha2::Digest;
            <[u8; 32]>::from(sha2::Sha256::digest(source.as_bytes()))
        });
        assert!(report.source_proof().external.is_empty());
        assert_eq!(report.reflection().entries.len(), 1);
        assert_eq!(report.reflection().entries[0].name, entry);
        assert_eq!(
            report.reflection().entries[0].stage,
            ShaderModuleStage::Compute
        );
        assert_eq!(report.reflection().entries[0].workgroup_size, [8, 1, 1]);
        assert!(!p.supports(&path));
    }
}
