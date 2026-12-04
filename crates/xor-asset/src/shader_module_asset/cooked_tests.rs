use super::*;
use crate::{AssetId, ImportPipeline};
use xor_xsl::shader_module::{ShaderModuleLimits, ShaderModuleTarget};
const KERNEL:&str="@group(0) @binding(0) var<storage,read_write> values:array<u32>; @compute @workgroup_size(8) fn main(@builtin(global_invocation_id) i:vec3<u32>){values[i.x]=i.x;}";
#[test]
fn source_cook_and_report_share_the_same_success_revision_and_compiler_identity() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("kernel.wgsl");
    std::fs::write(&path, KERNEL).unwrap();
    let pipe = ImportPipeline::new()
        .with_metadata_root(dir.path())
        .unwrap();
    let request = ModuleCompileRequest {
        asset_id: AssetId::from_virtual_path("kernel.wgsl"),
        target: ShaderModuleTarget::baseline(),
        limits: ShaderModuleLimits::default(),
    };
    let source = pipe.cook_shader_module(&path, &request).unwrap();
    let report = pipe.check_shader_module(&path, &request).unwrap();
    assert_eq!(source.report().version(), report.version());
    assert_eq!(source.report().digest(), report.digest());
    assert_eq!(source.report().source_proof(), report.source_proof());
    assert_eq!(source.wgsl(), KERNEL);
    assert_eq!(
        source.compiler_fingerprint(),
        xor_xsl::shader_module::compiler_fingerprint()
    );
    assert_eq!(pipe.cook_artifact_cache_stats().producer_calls, 1);
}
#[test]
fn python_cooked_source_is_real_module_wgsl_without_material_abi() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("kernel.xsl");
    let python = include_str!("../../../xor-xsl/src/python/lowering/tests/module/kernel.xsl");
    std::fs::write(&path, python).unwrap();
    let pipe = ImportPipeline::new()
        .with_metadata_root(dir.path())
        .unwrap();
    let request = ModuleCompileRequest {
        asset_id: AssetId::from_virtual_path("kernel.xsl"),
        target: ShaderModuleTarget::baseline(),
        limits: ShaderModuleLimits::default(),
    };
    let source = pipe.cook_shader_module(&path, &request).unwrap();
    assert!(source.wgsl().contains("@compute"));
    assert!(!source.wgsl().contains("XorSurface"));
    let module = xor_xsl::shader_module::compile_shader_module(
        source.wgsl(),
        "cooked.wgsl",
        &Default::default(),
    )
    .unwrap();
    assert_eq!(module.digest(), source.report().digest());
    assert_eq!(module.reflection().entries[0].name, "reverse_words");
}
