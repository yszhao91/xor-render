//! 对照原XSL权威产物，阻止注释伪入口、语法/类型错误被历史适配判成功。
use xor_render::{ShaderCompiler, ShaderSource, ShaderStage};

#[test]
fn rejects_invalid_syntax_types_and_comment_stage_spoofing() {
    let mut compiler = ShaderCompiler::new();
    for code in [
        "@vertex this is not WGSL",
        "@vertex fn main() -> @builtin(position) vec4<f32> { let bad: f32 = true; return vec4<f32>(0.0); }",
        "// @vertex\n@fragment fn main() -> @location(0) vec4<f32> { return vec4<f32>(1.0); }",
    ] {
        assert!(
            compiler
                .compile(ShaderSource::new("negative", code, ShaderStage::Vertex))
                .is_err()
        );
    }
    assert_eq!(compiler.stats().compile_count, 3);
    assert_eq!(compiler.stats().error_count, 3);
    assert_eq!(compiler.stats().success_count, 0);
}

#[test]
fn keeps_the_original_owner_artifact_identity_and_reflection() {
    let code = "@compute @workgroup_size(1) fn main() {}";
    let original =
        xor_xsl::shader_module::compile_shader_module(code, "owner", &Default::default()).unwrap();
    let mut compiler = ShaderCompiler::new();
    let result = compiler
        .compile(ShaderSource::new("adapter", code, ShaderStage::Compute))
        .unwrap();
    assert_eq!(result.program.digest(), original.digest());
    assert_eq!(result.program.reflection(), original.reflection());
    assert_eq!(result.program.source(), code);
    assert_eq!(compiler.stats().success_count, 1);
}

#[test]
fn substitutions_are_literal_and_independent_of_definition_order() {
    let code = "// ${A}\n@compute @workgroup_size(1) fn main() {}";
    let mut results = Vec::new();
    for definitions in [
        [("A", "${B}"), ("B", "expanded")],
        [("B", "expanded"), ("A", "${B}")],
    ] {
        let options = xor_render::ShaderCompileOptions {
            defines: definitions
                .into_iter()
                .map(|(k, v)| (k.into(), v.into()))
                .collect(),
            ..Default::default()
        };
        let mut compiler = ShaderCompiler::with_options(options);
        let result = compiler
            .compile(ShaderSource::new("template", code, ShaderStage::Compute))
            .unwrap();
        assert_eq!(
            result.program.source(),
            "// ${B}\n@compute @workgroup_size(1) fn main() {}"
        );
        results.push(result.program.digest());
    }
    assert_eq!(results[0], results[1]);
}
