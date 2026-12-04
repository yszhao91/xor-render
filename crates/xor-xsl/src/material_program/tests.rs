//! 公共程序合同的来源配对、版本边界与有界wire；不创建资产或GPU对象。
use super::*;
use crate::{material_graph::*, native_wgsl};
use std::sync::Arc;

const NATIVE: &str = "fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{var r=XorSurface();r.roughness=p.roughness;r.connected=4u;return r;}";
fn graph() -> Arc<MaterialGraph> {
    Arc::new(MaterialGraph::new(
        vec![MaterialGraphNode {
            id: 7,
            operation: MaterialGraphOperation::Constant {
                value: MaterialGraphValue::Scalar(0.4),
            },
        }],
        MaterialGraphSurfaceOutput {
            roughness: Some(7),
            ..Default::default()
        },
    ))
}
fn native(source: &str) -> MaterialProgramArtifact {
    MaterialProgramArtifact::Wgsl {
        interface: Default::default(),
        abi: native_wgsl::ABI_VERSION.into(),
        source: Arc::from(source),
    }
}

#[test]
fn graph_keeps_digest_cache_and_exact_author_arc_identity() {
    let source = graph();
    let old = shared_material_graph_program(source.clone()).unwrap();
    let artifact = MaterialProgramArtifact::Graph {
        graph: source.clone(),
    };
    let program = compile_material_program(&artifact, "graph").unwrap();
    assert_eq!(program.digest(), old.digest());
    assert!(std::ptr::eq(program.as_graph().unwrap(), old.as_ref()));
    assert!(program.as_wgsl().is_none());
    assert!(program.matches_artifact(&artifact));
    assert!(program.matches_artifact(&program.artifact()));
    assert!(!program.uses_time_seconds());
    assert!(program.parameter_interface().is_none());
    assert!(!program.matches_artifact(&MaterialProgramArtifact::Graph { graph: graph() }));
    assert!(!program.matches_artifact(&native(NATIVE)));
    assert_eq!(
        CompiledMaterialProgram::from_graph(old).digest(),
        program.digest()
    );
}

#[test]
fn native_roundtrip_preserves_source_bytes_abi_and_compiled_kind() {
    let artifact = native(NATIVE);
    let wire = serde_json::to_vec(&artifact).unwrap();
    let decoded: MaterialProgramArtifact = serde_json::from_slice(&wire).unwrap();
    assert_eq!(decoded, artifact);
    let program = compile_material_program(&decoded, "material.wgsl").unwrap();
    assert!(program.as_graph().is_none());
    assert_eq!(program.as_wgsl().unwrap().author_source(), NATIVE);
    assert_eq!(program.artifact(), decoded);
    assert!(program.matches_artifact(&decoded));
    assert!(!program.matches_artifact(&native(&format!("{NATIVE}\n"))));
    assert!(!program.matches_artifact(&MaterialProgramArtifact::Wgsl {
        interface: Default::default(),
        abi: "wrong".into(),
        source: Arc::from(NATIVE)
    }));
    assert!(!program.uses_uv1());
    assert!(!program.uses_time_seconds());
}

#[test]
fn common_program_exposes_actual_python_time_consumption_and_keeps_it_in_artifact() {
    let program = crate::compile_python(
        "def material():\n    return surface(roughness=time_seconds())\n",
        "clock.xsl",
    )
    .unwrap();
    assert!(program.uses_time_seconds());
    let restored = compile_material_program(&program.artifact(), "clock-cooked.wgsl").unwrap();
    assert!(restored.uses_time_seconds());
    assert_eq!(program.digest(), restored.digest());
}

#[test]
fn artifact_rejects_unknown_fields_wrong_abi_and_oversized_utf8_source() {
    let mut json = serde_json::to_value(native(NATIVE)).unwrap();
    json["extra"] = true.into();
    assert!(serde_json::from_value::<MaterialProgramArtifact>(json).is_err());
    let mut wrong = native(NATIVE);
    if let MaterialProgramArtifact::Wgsl { abi, .. } = &mut wrong {
        *abi = "xor-native-surface/99".into();
    }
    assert!(compile_material_program(&wrong, "wrong.wgsl").is_err());
    let oversized = native(&"中".repeat(native_wgsl::MAX_SOURCE_BYTES / 3 + 1));
    let wire = serde_json::to_vec(&oversized).unwrap();
    assert!(serde_json::from_slice::<MaterialProgramArtifact>(&wire).is_err());
    assert!(compile_material_program(&oversized, "large.wgsl").is_err());
}

#[test]
fn native_shape_charge_has_shared_preflight_and_is_not_dynamic_cost() {
    let program = compile_material_program(&native(NATIVE), "fee.wgsl").unwrap();
    assert!(program.logical_bytes() > NATIVE.len() as u64);
    assert!(native_wgsl::compile_working_bytes(NATIVE.len()).unwrap() >= program.logical_bytes());
    assert!(native_wgsl::compile_working_bytes(native_wgsl::MAX_SOURCE_BYTES + 1).is_err());
    assert_eq!(
        native_wgsl::compiler_fingerprint(),
        native_wgsl::compiler_fingerprint()
    );
}
