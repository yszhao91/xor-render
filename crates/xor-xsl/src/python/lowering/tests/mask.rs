//! Python通过公开编译入口形成独立遮罩，保持主表面的真实帧输入。
use super::*;

#[test]
fn python_mask_uses_uv0_and_standard_math_without_surface_context() {
    let program = compile(
        r#"
def shared(value: float) -> float:
    return value * value

def material():
    return surface(emissive=vec3(shared(time_seconds())))

def material_mask():
    return radial_mask(uv(), vec2(0.5), 0.2, 0.4) * shared(0.75)
"#,
    );
    let native = program.as_wgsl().unwrap();
    assert!(native.reflection().uses_time_seconds);
    let mask = native.mask().unwrap();
    assert!(mask.uses_uv0);
    assert!(mask.source.contains("length("));
    assert!(!mask.source.contains("XorSurfaceInput"));
    assert!(!mask.source.contains("time_seconds"));
    assert!(
        !mask
            .source
            .contains(&native.emission().unwrap().exports.material)
    );
}

#[test]
fn python_mask_context_errors_keep_original_author_location() {
    for expression in [
        "time_seconds()",
        "uv(1).x",
        "world_position().x",
        "param(\"roughness\")",
        "texture(\"base_color\").a",
        "dpdx(uv().x)",
        "camera_position().x",
    ] {
        let source = format!(
            "def material():\n    return surface()\n\ndef material_mask():\n    return {expression}\n"
        );
        let error = compile_xsl(&source, "mask.xsl").unwrap_err();
        assert_eq!(error.filename, "mask.xsl");
        assert_eq!(error.line, 5, "{error}");
        assert!(error.column > 0);
    }
}

#[test]
fn python_mask_helper_cannot_capture_surface_context_or_named_values() {
    for helper in ["time_seconds()", "param(\"roughness\")", "amount"] {
        let source = format!(
            "amount = parameter(\"amount\", f32, default=0.5)\n\
             def helper() -> float:\n    return {helper}\n\
             def material():\n    return surface()\n\
             def material_mask():\n    return helper()\n"
        );
        let error = compile_xsl(&source, "helper-mask.xsl").unwrap_err();
        assert_eq!(error.line, 3, "{error}");
    }
}

#[test]
fn python_mask_rejects_non_scalar_results_and_root_reentry() {
    reject(
        "def material():\n    return surface()\ndef material_mask():\n    return uv()\n",
        "类型不匹配",
    );
    reject(
        "def material():\n    return surface(roughness=material_mask())\ndef material_mask():\n    return 0.5\n",
        "独立作者根",
    );
}

#[test]
fn module_helpers_keep_the_same_name_outside_surface_mask_contract() {
    let source = "def material_mask(value:f32)->f32:\n    return value * value\n@compute(workgroup_size=(1,1,1))\ndef main():\n    result=material_mask(0.5)\n";
    crate::frontend::compile_python_module(source, "普通Module.xsl", &Default::default()).unwrap();
}
