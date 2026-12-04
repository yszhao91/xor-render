use super::*;

#[test]
fn malformed_source_rejects_without_advancing_then_recovers_same_cook() {
    let temp = tempfile::TempDir::new().unwrap();
    let path = temp.path().join("kernel.wgsl");
    let p = pipeline(temp.path());
    let r = request("kernel.wgsl");
    fs::write(&path, NATIVE).unwrap();
    let first = p.check_shader_module(&path, &r).unwrap();
    for bad in [
        "@compute @workgroup_size(8) fn main(@builtin(position) p:vec4<f32>) {}",
        "@compute @workgroup_size(8) fn main(@builtin(local_invocation_index) i:u32) { if i==0u {workgroupBarrier();} }",
        "fn surface() -> f32 { return 1.0; }",
    ] {
        fs::write(&path, bad).unwrap();
        assert!(p.check_shader_module(&path, &r).is_err());
        assert_eq!(p.get_version(&r.asset_id), Some(first.version()));
    }
    fs::write(&path, NATIVE).unwrap();
    let recovered = p.check_shader_module(&path, &r).unwrap();
    assert_eq!(recovered.version(), first.version());
    assert_eq!(recovered.digest(), first.digest());
}

#[test]
fn wrong_language_extension_path_and_zero_limits_never_publish() {
    let temp = tempfile::TempDir::new().unwrap();
    let p = pipeline(temp.path());
    for (name, source) in [
        ("bad.xsl", NATIVE),
        ("bad.wgsl", PYTHON),
        ("bad.hlsl", NATIVE),
    ] {
        let path = temp.path().join(name);
        fs::write(&path, source).unwrap();
        let r = request(name);
        assert!(p.check_shader_module(&path, &r).is_err());
        assert_eq!(p.get_version(&r.asset_id), None);
    }
    let outside = tempfile::TempDir::new().unwrap();
    let path = outside.path().join("outside.wgsl");
    fs::write(&path, NATIVE).unwrap();
    let r = request("outside.wgsl");
    assert!(p.check_shader_module(&path, &r).is_err());
    assert_eq!(p.get_version(&r.asset_id), None);
    let path = temp.path().join("zero.wgsl");
    fs::write(&path, NATIVE).unwrap();
    for limits in [
        ShaderModuleLimits {
            max_source_bytes: 0,
            ..Default::default()
        },
        ShaderModuleLimits {
            max_resources: 0,
            ..Default::default()
        },
        ShaderModuleLimits {
            max_entry_points: 0,
            ..Default::default()
        },
    ] {
        let r = ModuleCompileRequest {
            limits,
            ..request("zero.wgsl")
        };
        assert!(p.check_shader_module(&path, &r).is_err());
        assert_eq!(p.get_version(&r.asset_id), None);
    }
    let wrong_id = request("different.wgsl");
    assert!(p.check_shader_module(&path, &wrong_id).is_err());
    assert_eq!(p.get_version(&wrong_id.asset_id), None);
}
