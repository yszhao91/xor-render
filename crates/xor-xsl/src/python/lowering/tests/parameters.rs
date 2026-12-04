//! 声明、只读引用和同一Artifact身份走公开前端；不执行Host构造默认值。
use super::*;
#[test]
fn typed_module_parameters_keep_external_names_and_all_seven_value_types() {
    let program = compile(
        r#"
enabled = parameter("启用", bool, default=True)
signed = parameter("signed", i32, default=-2147483648)
mask = parameter("mask", u32, default=u32(4294967295))
gain = parameter("gain", f32, default=-0.0)
v2 = parameter("v2", vec2, default=vec2(0.1,0.2))
v3 = parameter("v3", vec3, default=vec3(vec2(0.1),0.3))
v4 = parameter("v4", vec4, default=vec4(1.0))
def helper(color):
    return color * gain if enabled else v4.rgb
def material():
    return surface(base_color=helper(v3)+vec3(v2,0.0),roughness=float(signed)+float(mask))
"#,
    );
    let interface = program.parameter_interface().unwrap();
    assert_eq!(interface.declarations().len(), 7);
    assert_eq!(
        interface.get("gain").unwrap().default_cell()[0],
        0x8000_0000
    );
    assert_eq!(
        interface.get("signed").unwrap().default_cell()[0],
        0x8000_0000
    );
    assert_eq!(interface.get("mask").unwrap().default_cell()[0], u32::MAX);
    assert_eq!(
        program.as_wgsl().unwrap().reflection().named_parameter_mask,
        0x7f
    );
    assert_eq!(
        program
            .as_wgsl()
            .unwrap()
            .emission()
            .unwrap()
            .parameter_imports
            .len(),
        7
    );
    let restored =
        crate::compile_material_program(&program.artifact(), "parameters-cooked.wgsl").unwrap();
    assert_eq!(program.digest(), restored.digest());
    assert!(restored.matches_artifact(&program.artifact()));
    assert_eq!(restored.parameter_interface(), Some(interface));
}
#[test]
fn local_alias_rename_is_not_external_identity_but_default_changes_program_digest() {
    let source = "gain = parameter(\"风速\", f32, default=0.5)\ndef material():\n    return surface(roughness=gain)\n";
    let first = compile(source);
    let renamed = compile(&source.replace("gain", "factor"));
    assert_eq!(first.digest(), renamed.digest());
    let changed = compile(&source.replace("default=0.5", "default=0.6"));
    assert_ne!(first.digest(), changed.digest());
    assert_eq!(
        first.parameter_interface().unwrap().layout_digest(),
        changed.parameter_interface().unwrap().layout_digest()
    );
    assert!(!first.matches_artifact(&changed.artifact()));
}
#[test]
fn named_default_zero_cannot_be_used_to_prove_uniform_derivative_control() {
    let source = "flag = parameter(\"flag\", bool, default=False)\ndef material():\n    value = 0.0\n    if flag:\n        value = dpdx(uv().x)\n    return surface(roughness=value)\n";
    let error = crate::compile_python(source, "parameter-control.xsl").unwrap_err();
    assert_eq!(error.line, 5, "{error}");
    assert!(error.message.contains("非一致控制流"), "{error}");
}
#[test]
fn same_named_time_parameter_does_not_invent_host_clock_consumption() {
    let program = compile(
        "clock = parameter(\"time_seconds\", f32, default=1.0)\ndef material():\n    return surface(roughness=clock)\n",
    );
    assert!(!program.uses_time_seconds());
}
#[test]
fn declaration_errors_keep_source_position_and_do_not_become_host_execution() {
    for (source, expected) in [
        (
            "a=parameter(\"same\",f32,default=0.5)\nb=parameter(\"same\",f32,default=0.6)\ndef material():\n    return surface()",
            "名称重复",
        ),
        (
            "a=parameter(\"a\",f32,default=1)\ndef material():\n    return surface()",
            "同型",
        ),
        (
            "a=parameter(\"a\",f32,default=time_seconds())\ndef material():\n    return surface()",
            "构造",
        ),
        (
            "a=parameter(\"a\",f32,default=1e100)\ndef material():\n    return surface()",
            "有限f32",
        ),
        (
            "a=parameter(\"a\",f32,default=0.5)\ndef helper(x=a):\n    return x\ndef material():\n    return surface(roughness=helper())",
            "定义期",
        ),
        (
            "def material():\n    a=parameter(\"a\",f32,default=0.5)\n    return surface()",
            "模块赋值",
        ),
    ] {
        reject(source, expected);
    }
    let source =
        "# 声明位置\na=parameter(\"a\",f32,default=1)\ndef material():\n    return surface()";
    let error = crate::compile_python(source, "参数.xsl").unwrap_err();
    assert_eq!((error.filename.as_str(), error.line), ("参数.xsl", 2));
}
#[test]
fn parameter_budget_rejects_33_declarations_and_deep_unary_default() {
    let mut source = (0..33)
        .map(|i| format!("p{i}=parameter(\"p{i}\",f32,default=0.0)\n"))
        .collect::<String>();
    source.push_str("def material():\n    return surface()\n");
    reject(&source, "最多32项");
    let source = format!(
        "p=parameter(\"p\",f32,default={}0.0)\ndef material():\n    return surface()",
        "+".repeat(70)
    );
    reject(&source, "64层AST预算");
}
