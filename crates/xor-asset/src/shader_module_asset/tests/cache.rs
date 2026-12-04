use super::*;

#[test]
fn cook_cache_revalidates_limits_source_target_and_success_revision() {
    let temp = tempfile::TempDir::new().unwrap();
    let path = temp.path().join("kernel.wgsl");
    fs::write(&path, NATIVE).unwrap();
    let r = request("kernel.wgsl");
    let p = pipeline(temp.path());
    let first = p.check_shader_module(&path, &r).unwrap();
    let second = p.check_shader_module(&path, &r).unwrap();
    assert_eq!(first.digest(), second.digest());
    assert_eq!(first.version(), second.version());
    assert_eq!(p.cook_artifact_cache_stats().producer_calls, 1);
    assert_eq!(p.cook_artifact_cache_stats().hits, 1);

    let low = ModuleCompileRequest {
        limits: ShaderModuleLimits {
            max_ir_items: 0,
            ..r.limits
        },
        ..r
    };
    assert!(p.check_shader_module(&path, &low).is_err());
    assert_eq!(p.get_version(&r.asset_id), Some(first.version()));
    assert_eq!(
        p.check_shader_module(&path, &r).unwrap().version(),
        first.version()
    );

    let other = ModuleCompileRequest {
        target: ShaderModuleTarget::from_naga29_bits(1).unwrap(),
        ..r
    };
    let changed_target = p.check_shader_module(&path, &other).unwrap();
    assert_ne!(changed_target.digest(), first.digest());
    assert_eq!(changed_target.version().get(), 2);

    fs::write(&path, NATIVE.replace("7u", "9u")).unwrap();
    let changed_source = p.check_shader_module(&path, &other).unwrap();
    assert_ne!(changed_source.digest(), changed_target.digest());
    assert_eq!(changed_source.version().get(), 3);
    fs::remove_file(&path).unwrap();
    assert!(p.check_shader_module(&path, &other).is_err());
    assert_eq!(p.get_version(&r.asset_id), Some(changed_source.version()));
    // 旧报告不借文件、IR或磁盘cache，仍保自己的成功证明。
    assert_eq!(first.source_proof().main.bytes, NATIVE.len() as u64);
}

#[test]
fn persistent_cache_restores_only_verified_cook_and_reports_real_misses() {
    let temp = tempfile::TempDir::new().unwrap();
    let path = temp.path().join("kernel.xsl");
    fs::write(&path, PYTHON).unwrap();
    let r = request("kernel.xsl");
    let first = {
        let p = pipeline(temp.path());
        p.check_shader_module(&path, &r).unwrap()
    };
    let p = pipeline(temp.path());
    let restored = p.check_shader_module(&path, &r).unwrap();
    assert_eq!(restored.version(), first.version());
    assert_eq!(restored.digest(), first.digest());
    assert_eq!(restored.reflection(), first.reflection());
    assert_eq!(p.cook_artifact_cache_stats().hits, 1);
    assert_eq!(p.cook_artifact_cache_stats().producer_calls, 0);
}
