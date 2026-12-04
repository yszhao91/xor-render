//! Mask是可选作者程序，不升级无Mask旧产物；版本与IR必须双向配对。
use super::*;
use crate::native_wgsl;
use std::sync::Arc;
const SURFACE: &str = "fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{var r=XorSurface();r.roughness=p.roughness;r.connected=4u;return r;}";
const MASK: &str = "fn material_mask(uv:vec2<f32>)->f32{return step(0.5,uv.x);}";
fn compile(source: &str) -> Arc<CompiledMaterialProgram> {
    let program = native_wgsl::compile(source, "optional-mask.wgsl", &Default::default()).unwrap();
    Arc::new(CompiledMaterialProgram::Wgsl(program))
}
fn abi(artifact: &MaterialProgramArtifact) -> &str {
    let MaterialProgramArtifact::Wgsl { abi, .. } = artifact else {
        panic!("要求Native产物");
    };
    abi
}
#[test]
fn optional_mask_artifact_roundtrip_versions_follow_validated_ir() {
    for (source, has_mask) in [
        (SURFACE.to_owned(), false),
        (format!("{SURFACE}\n{MASK}"), true),
    ] {
        let program = compile(&source);
        let artifact = program.artifact();
        assert_eq!(
            abi(&artifact),
            if has_mask {
                native_wgsl::MASK_ABI_VERSION
            } else {
                native_wgsl::ABI_VERSION
            }
        );
        let bytes = serde_json::to_vec(&artifact).unwrap();
        let restored_artifact: MaterialProgramArtifact = serde_json::from_slice(&bytes).unwrap();
        let restored = compile_material_program(&restored_artifact, "source-free.wgsl").unwrap();
        assert_eq!(restored.digest(), program.digest());
        assert_eq!(restored.artifact(), artifact);
        assert!(restored.matches_artifact(&artifact));
        assert_eq!(restored.as_wgsl().unwrap().mask().is_some(), has_mask);
        if has_mask {
            let actual = restored.as_wgsl().unwrap().mask().unwrap();
            let expected = program.as_wgsl().unwrap().mask().unwrap();
            assert_eq!(actual.source, expected.source);
            assert_eq!(actual.function, expected.function);
            assert_eq!(actual.uses_uv0, expected.uses_uv0);
            assert!(actual.uses_uv0);
        }
    }
}
#[test]
fn mask_under_v4_and_missing_mask_under_v5_are_rejected_not_reinterpreted() {
    for source in [SURFACE.to_owned(), format!("{SURFACE}\n{MASK}")] {
        let program = compile(&source);
        let mut artifact = program.artifact();
        let MaterialProgramArtifact::Wgsl { abi, .. } = &mut artifact else {
            unreachable!()
        };
        *abi = if program.as_wgsl().unwrap().mask().is_some() {
            native_wgsl::ABI_VERSION
        } else {
            native_wgsl::MASK_ABI_VERSION
        }
        .into();
        assert!(!program.matches_artifact(&artifact));
        let error = compile_material_program(&artifact, "wrong-mask-abi.wgsl")
            .unwrap_err()
            .to_string();
        assert!(error.contains("Mask根不一致"), "{error}");
    }
}
#[test]
fn python_mask_uses_same_artifact_and_survives_source_free_cold_compile() {
    let source = "def material():\n    return surface(roughness=0.5)\n\ndef material_mask():\n    return 0.25\n";
    let program = crate::compile_python(source, "optional-mask.xsl").unwrap();
    let artifact = program.artifact();
    assert_eq!(abi(&artifact), native_wgsl::MASK_ABI_VERSION);
    let restored = compile_material_program(&artifact, "package-only.wgsl").unwrap();
    assert_eq!(restored.digest(), program.digest());
    assert!(restored.as_wgsl().unwrap().mask().is_some());
    assert!(!restored.as_wgsl().unwrap().mask().unwrap().uses_uv0);
    // 固定旧reader的ABI4准入守卫：带Mask不能借相同封套被旧reader默读。
    assert_ne!(abi(&artifact), "xor-native-surface/4");
}
