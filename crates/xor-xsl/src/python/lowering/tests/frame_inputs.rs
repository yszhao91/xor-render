//! ABI2真实帧/视图输入沿同一Python类型与共同一致性门，不产生编译器私有时钟。
use super::*;
const FUNCTIONS: [&str; 7] = [
    "time_seconds",
    "camera_position",
    "camera_forward",
    "is_orthographic",
    "fragment_position",
    "viewport_origin",
    "viewport_size",
];
#[test]
fn python_frame_inputs_preserve_actual_scalar_vector_and_projection_types() {
    let program = compile(
        r#"
def material():
    elapsed = time_seconds()
    position = camera_position()
    forward = camera_forward()
    local = (fragment_position() - viewport_origin()) / viewport_size()
    mode = 1.0 if is_orthographic() else 0.5
    return surface(base_color=vec3(local,elapsed)*mode,emissive=position+forward)
"#,
    );
    assert_eq!(crate::native_wgsl::ABI_VERSION, "xor-native-surface/4");
    assert!(!program.as_wgsl().unwrap().reflection().uses_uv1);
    assert!(!program.as_wgsl().unwrap().reflection().has_derivatives);
}
#[test]
fn host_view_fields_are_uniform_but_fragment_position_remains_varying() {
    for condition in [
        "time_seconds() > 0.0",
        "camera_position().x > 0.0",
        "camera_forward().y > 0.0",
        "is_orthographic()",
        "viewport_origin().x > 0.0",
        "viewport_size().x > 1.0",
    ] {
        let source = format!(
            "def material():\n    value = 0.0\n    if {condition}:\n        value = dpdx(uv().x)\n    return surface(roughness=value)\n"
        );
        let program = compile(&source);
        assert!(program.requires_specialization());
    }
    let source = "def material():\n    value = 0.0\n    if fragment_position().x > 0.5:\n        value = dpdx(uv().x)\n    return surface(roughness=value)\n";
    let error = crate::compile_python(source, "fragment-control.xsl").unwrap_err();
    assert_eq!(error.filename, "fragment-control.xsl");
    assert_eq!(error.line, 4, "{error}");
    assert!(error.message.contains("非一致控制流"), "{error}");
}
#[test]
fn frame_inputs_reject_definition_time_reads_and_all_explicit_arguments() {
    for function in FUNCTIONS {
        reject(
            &format!("VALUE = {function}()\ndef material():\n    return surface()"),
            "定义期常量",
        );
        reject(
            &format!(
                "def value(x={function}()):\n    return x\ndef material():\n    value()\n    return surface()"
            ),
            "定义期常量",
        );
        reject(
            &format!("def material():\n    {function}(0)\n    return surface()"),
            "上下文函数参数不匹配",
        );
    }
}
