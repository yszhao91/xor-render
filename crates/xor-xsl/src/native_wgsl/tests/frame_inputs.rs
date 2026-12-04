//! ABI2保原11字段位置并验证发射后的实际成员；旧ABI不静默补零或改写身份。
use super::*;
#[test]
fn native_frame_input_abi2_preserves_layout_and_real_linked_exports() {
    let source = r#"
fn material(input:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {
    let pixel=(input.fragment_position-input.viewport_origin)/input.viewport_size;
    var result=XorSurface();
    result.base_color=vec3<f32>(pixel,input.time_seconds);
    result.emissive=input.camera_position+input.camera_forward;
    result.roughness=select(0.5,1.0,input.orthographic);
    result.connected=13u;
    return result;
}"#;
    let program = compile(source, "frame-inputs.wgsl", &Default::default()).unwrap();
    let emission = program.emission().unwrap();
    let module = compiler::parse(&emission.source).unwrap();
    compiler::validate(&module).unwrap();
    let input = module
        .types
        .iter()
        .find(|(_, ty)| ty.name.as_ref() == Some(&emission.exports.input))
        .unwrap()
        .1;
    let naga::TypeInner::Struct { members, .. } = &input.inner else {
        panic!("输入导出必须是实际Struct");
    };
    assert_eq!(members.len(), 18);
    for (member, export) in members[..6].iter().zip(&emission.exports.input_uv_fields) {
        assert_eq!(member.name.as_ref(), Some(export));
    }
    for (member, name) in members[6..].iter().zip([
        "world_position",
        "world_position_dx",
        "world_position_dy",
        "normal_world",
        "tangent_world",
        "time_seconds",
        "camera_position",
        "camera_forward",
        "orthographic",
        "fragment_position",
        "viewport_origin",
        "viewport_size",
    ]) {
        assert_eq!(member.name.as_deref(), Some(name));
    }
    assert!(matches!(
        module.types[members[11].ty].inner,
        naga::TypeInner::Scalar(naga::Scalar {
            kind: naga::ScalarKind::Float,
            width: 4
        })
    ));
    assert!(matches!(
        module.types[members[14].ty].inner,
        naga::TypeInner::Scalar(naga::Scalar {
            kind: naga::ScalarKind::Bool,
            ..
        })
    ));
    assert_eq!(ABI_VERSION, "xor-native-surface/4");
}
#[test]
fn previous_surface_abi_is_explicitly_rejected_instead_of_compatibility_defaults() {
    let artifact = crate::MaterialProgramArtifact::Wgsl {
        interface: Default::default(),
        abi: "xor-native-surface/3".into(),
        source: SIMPLE.into(),
    };
    let error = crate::compile_material_program(&artifact, "previous-abi.wgsl").unwrap_err();
    assert!(
        error.to_string().contains("要求xor-native-surface/4"),
        "{error}"
    );
}
