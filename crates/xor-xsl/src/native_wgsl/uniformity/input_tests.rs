//! 直接检查已验证Naga IR，独立区分真实帧字段与实例/片元字段。
use super::*;

fn checked(author: &str, abi: &str) -> Result<()> {
    let source = format!("{author}\n{abi}");
    let module = naga::front::wgsl::parse_str(&source).unwrap();
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    let material = module
        .functions
        .iter()
        .find(|(_, function)| function.name.as_deref() == Some("material"))
        .unwrap()
        .0;
    validate(&module, material)
}
fn material(condition: &str) -> String {
    format!(
        "fn material(input:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{{var result=XorSurface();if {condition} {{result.roughness=dpdx(input.uv0.x);}}return result;}}"
    )
}

#[test]
fn abi2_frame_and_view_fields_allow_uniform_derivative_control() {
    for condition in [
        "input.time_seconds>0.0",
        "input.camera_position.x>0.0",
        "input.camera_forward.x>0.0",
        "input.orthographic",
        "input.viewport_origin.x>0.0",
        "input.viewport_size.x>0.0",
    ] {
        assert!(
            checked(&material(condition), &super::super::abi_source()).is_ok(),
            "{condition}"
        );
    }
}

#[test]
fn abi2_original_fragment_and_instance_fields_remain_varying() {
    for field in [
        "uv0",
        "uv1",
        "uv0_dx",
        "uv0_dy",
        "uv1_dx",
        "uv1_dy",
        "world_position",
        "world_position_dx",
        "world_position_dy",
        "normal_world",
        "tangent_world",
        "fragment_position",
    ] {
        let condition = format!("input.{field}.x>0.0");
        assert!(
            checked(&material(&condition), &super::super::abi_source()).is_err(),
            "{field}"
        );
    }
    assert!(checked(&material("p.roughness>0.0"), &super::super::abi_source()).is_err());
}

#[test]
fn abi2_uniform_helper_arguments_keep_actual_callsite_qualification() {
    let source = "fn helper(flag:bool,value:f32)->f32{if flag{return dpdx(value);}return 0.0;}fn material(input:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{var r=XorSurface();r.roughness=helper(input.time_seconds>0.0,input.uv0.x);return r;}";
    assert!(checked(source, &super::super::abi_source()).is_ok());
    assert!(
        checked(
            &source.replace("input.time_seconds>0.0", "p.roughness>0.0"),
            &super::super::abi_source()
        )
        .is_err()
    );
}

#[test]
fn ordinary_or_inexact_abi_named_structs_cannot_claim_uniform_fields() {
    let ordinary = "struct UserInput{time_seconds:f32,uv:vec2<f32>,}fn material(input:UserInput)->f32{if input.time_seconds>0.0{return dpdx(input.uv.x);}return 0.0;}";
    assert!(checked(ordinary, "").is_err());
    let changed = &super::super::abi_source().replace("time_seconds: f32", "time_seconds: u32");
    assert_ne!(changed, &super::super::abi_source());
    assert!(checked(&material("input.time_seconds>0u"), changed).is_err());
}

#[test]
fn abi2_context_survives_helper_box_array_and_return_without_reseeding() {
    let source = r#"
struct ContextBox { value:XorSurfaceInput, }
fn wrap(input:XorSurfaceInput)->ContextBox { return ContextBox(input); }
fn unwrap(boxed:ContextBox)->XorSurfaceInput { return boxed.value; }
fn array_copy(input:XorSurfaceInput)->XorSurfaceInput {
    let values=array<XorSurfaceInput,2>(input,input);return values[0];
}
fn material(input:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {
    let copied=array_copy(unwrap(wrap(input)));var r=XorSurface();
    if copied.time_seconds>0.0 && copied.camera_position.x>0.0 {r.roughness=dpdx(input.uv0.x);}
    return r;
}"#;
    assert!(checked(source, &super::super::abi_source()).is_ok());
    let varying = source.replace(
        "copied.time_seconds>0.0 && copied.camera_position.x>0.0",
        "copied.fragment_position.x>0.0",
    );
    assert!(checked(&varying, &super::super::abi_source()).is_err());
}

#[test]
fn abi2_pointer_writeback_cannot_restore_uniform_time_or_camera_qualification() {
    let source = r#"
fn write_time(dst:ptr<function,XorSurfaceInput>,value:f32) { (*dst).time_seconds=value; }
fn write_camera(dst:ptr<function,XorSurfaceInput>,value:f32) { (*dst).camera_position.x=value; }
fn material(input:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {
    var copied=input;write_time(&copied,input.fragment_position.x);var r=XorSurface();
    if copied.time_seconds>0.0 {r.roughness=dpdx(input.uv0.x);}return r;
}"#;
    assert!(checked(source, &super::super::abi_source()).is_err());
    let camera = source
        .replace(
            "write_time(&copied,input.fragment_position.x)",
            "write_camera(&copied,p.roughness)",
        )
        .replace(
            "if copied.time_seconds>0.0",
            "if copied.camera_position.x>0.0",
        );
    assert!(checked(&camera, &super::super::abi_source()).is_err());
}
