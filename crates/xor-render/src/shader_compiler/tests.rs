//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_compiler_creation() {
    let compiler = ShaderCompiler::new();
    assert_eq!(compiler.stats().compile_count, 0);
}

#[test]
fn test_compile_vertex_shader() {
    let mut compiler = ShaderCompiler::new();
    let source = ShaderSource::new(
        "test_vertex",
        "@vertex fn main() -> @builtin(position) vec4<f32> { return vec4<f32>(0.0); }",
        ShaderStage::Vertex,
    );

    let result = compiler.compile(source);
    assert!(result.is_ok());
    assert_eq!(compiler.stats().compile_count, 1);
    assert_eq!(compiler.stats().success_count, 1);
}

#[test]
fn test_compile_fragment_shader() {
    let mut compiler = ShaderCompiler::new();
    let source = ShaderSource::new(
        "test_fragment",
        "@fragment fn main() -> @location(0) vec4<f32> { return vec4<f32>(1.0); }",
        ShaderStage::Fragment,
    );

    let result = compiler.compile(source);
    assert!(result.is_ok());
}

#[test]
fn test_compile_empty_shader() {
    let mut compiler = ShaderCompiler::new();
    let source = ShaderSource::new("empty", "", ShaderStage::Vertex);

    let result = compiler.compile(source);
    assert!(result.is_err());
    assert_eq!(compiler.stats().error_count, 1);
}

#[test]
fn test_compile_missing_entry_point() {
    let mut compiler = ShaderCompiler::new();
    let source = ShaderSource::new(
        "no_entry",
        "fn helper() -> f32 { return 1.0; }",
        ShaderStage::Vertex,
    );

    let result = compiler.compile(source);
    assert!(result.is_err());
}

#[test]
fn test_preprocess_defines() {
    let mut compiler = ShaderCompiler::new();
    let mut options = ShaderCompileOptions::default();
    options
        .defines
        .insert("MAX_LIGHTS".to_string(), "8".to_string());
    compiler.set_options(options);

    let source = ShaderSource::new(
        "test",
        "@vertex fn main() -> @builtin(position) vec4<f32> { let count = ${MAX_LIGHTS}; return vec4<f32>(0.0); }",
        ShaderStage::Vertex,
    );

    let result = compiler.compile(source);
    assert!(result.is_ok());
    let module = result.unwrap().module;
    assert!(module.source.source.contains("let count = 8;"));
}

#[test]
fn test_compiler_stats() {
    let mut compiler = ShaderCompiler::new();

    // 成功编译
    let source1 = ShaderSource::new(
        "test1",
        "@vertex fn main() -> @builtin(position) vec4<f32> { return vec4<f32>(0.0); }",
        ShaderStage::Vertex,
    );
    let _ = compiler.compile(source1);

    // 失败编译
    let source2 = ShaderSource::new("test2", "", ShaderStage::Vertex);
    let _ = compiler.compile(source2);

    assert_eq!(compiler.stats().compile_count, 2);
    assert_eq!(compiler.stats().success_count, 1);
    assert_eq!(compiler.stats().error_count, 1);
}

#[test]
fn test_reset_stats() {
    let mut compiler = ShaderCompiler::new();
    let source = ShaderSource::new(
        "test",
        "@vertex fn main() -> @builtin(position) vec4<f32> { return vec4<f32>(0.0); }",
        ShaderStage::Vertex,
    );
    let _ = compiler.compile(source);

    assert_eq!(compiler.stats().compile_count, 1);

    compiler.reset_stats();
    assert_eq!(compiler.stats().compile_count, 0);
}

#[test]
fn test_compile_compute_shader() {
    let mut compiler = ShaderCompiler::new();
    let source = ShaderSource::new(
        "test_compute",
        "@compute @workgroup_size(8, 8, 1) fn main() {}",
        ShaderStage::Compute,
    );

    let result = compiler.compile(source);
    assert!(result.is_ok());
}

#[test]
fn test_custom_options() {
    let options = ShaderCompileOptions {
        optimize: false,
        debug_info: true,
        ..Default::default()
    };

    let compiler = ShaderCompiler::with_options(options);
    assert!(!compiler.options().optimize);
    assert!(compiler.options().debug_info);
}
