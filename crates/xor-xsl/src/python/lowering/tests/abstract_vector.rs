//! 两种独立作者语言共走创建期 Core，逐位核对具体化与既有 f32 对照。
use super::numeric::words;
use crate::{compile_xsl, frontend::compile_python_module, shader_module::*};

const PYTHON: &str = include_str!("abstract_vector/abstract_vector.xsl");
const WGSL: &str = include_str!("abstract_vector/abstract_vector.wgsl");
const ENTRY: &str = "@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    pass\n";

#[test]
fn abstract_vectors_keep_creation_precision_and_concrete_annotations() {
    let options = ShaderModuleOptions {
        target: ShaderModuleTarget::from_naga29_bits(
            naga::valid::Capabilities::SHADER_FLOAT16.bits(),
        )
        .unwrap(),
        ..Default::default()
    };
    let python = compile_python_module(PYTHON, "向量.xsl", &options).unwrap();
    let native = compile_shader_module(WGSL, "向量.wgsl", &options).unwrap();
    let expected = [
        1.0f32,
        2.0,
        1.0 + 1.0 / 1024.0,
        2.0 + 1.0 / 512.0,
        1.0,
        4.0,
        -2.0,
        -1.0,
        2.0,
        0.0,
    ]
    .map(f32::to_bits);
    assert_eq!(words(&python), expected);
    assert_eq!(words(&native), expected);
    assert_eq!(python.reflection().entries, native.reflection().entries);
    assert_eq!(python.reflection().resources, native.reflection().resources);
}

#[test]
fn abstract_vectors_report_original_source_for_shape_context_and_lanes() {
    for (line, diagnostic) in [
        (
            "a = abstract_vec3(abstract_float(1.0), abstract_float(2.0))",
            "等宽",
        ),
        ("a = abstract_vec2(abstract_float(1.0), 2.0)", "浮点标量"),
        ("a = abstract_vec2(abstract_float(1.0)) + vec2(2.0)", "混用"),
        (
            "a = abstract_vec2(abstract_float(1.0)) + abstract_vec3(abstract_float(2.0))",
            "形状",
        ),
        ("a = vec3(abstract_vec2(abstract_float(1.0)))", "分量数量"),
        ("a: uvec2 = abstract_vec2(abstract_float(1.0))", "具体化"),
        ("a = abstract_vec2(abstract_float(1.0)).z", "Swizzle"),
        ("a = abstract_vec2(abstract_float(1.0))[2]", "下标越界"),
        (
            "a = abstract_vec2(abstract_float(1.0)) / abstract_vec2(abstract_float(0.0))",
            "Module ",
        ),
        ("a: vec2 = abstract_vec2(abstract_float(1e300))", "Module "),
    ] {
        let source = format!("# 中文注释\n{line}\n{ENTRY}");
        let error = compile_python_module(&source, "向量.xsl", &Default::default()).unwrap_err();
        assert_eq!((&*error.filename, error.line), ("向量.xsl", 2), "{error}");
        assert!(error.message.contains(diagnostic), "{line}: {error}");
    }
    let runtime = "a = abstract_vec2(abstract_float(1.0))\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    b = vec2(a)\n";
    assert!(
        compile_python_module(runtime, "向量.xsl", &Default::default())
            .unwrap_err()
            .message
            .contains("Module创建期")
    );
    assert!(
        compile_xsl("v = abstract_vec2()", "材质.xsl")
            .unwrap_err()
            .message
            .contains("Module创建期")
    );
}
