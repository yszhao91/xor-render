use super::*;

#[test]
fn utf8_positions_clamp_invalid_boundaries_and_preserve_eof_columns() {
    let source = "中x\né";
    assert_eq!(source_position(source, 1), (0, 1, 1));
    assert_eq!(source_position(source, 6), (5, 2, 1));
    assert_eq!(source_position(source, 999), (7, 2, 2));
    let error = diagnostic::ShaderModuleDiagnostic::at(
        source,
        "source.wgsl",
        6,
        ShaderModuleDiagnosticKind::Parse,
        "测试",
    );
    assert_eq!((error.offset, error.line, error.column), (5, 2, 1));
}

#[test]
fn parse_diagnostic_keeps_original_unicode_filename_and_token_offset() {
    let source = "// 中文\n@compute @workgroup_size(1) fn main() {\n    let value = ?;\n}";
    let error = compile_shader_module(source, "材质/计算.wgsl", &Default::default()).unwrap_err();
    assert_eq!(error.kind, ShaderModuleDiagnosticKind::Parse);
    assert_eq!(error.filename, "材质/计算.wgsl");
    assert_eq!(error.offset, source.find('?').unwrap());
    assert_eq!((error.line, error.column), (3, 17));
}

#[test]
fn an_eof_parse_error_does_not_silently_jump_back_to_the_first_line() {
    let source = "// 中文\n@compute @workgroup_size(1) fn main() {";
    let error = compile_shader_module(source, "eof.wgsl", &Default::default()).unwrap_err();
    assert_eq!(error.kind, ShaderModuleDiagnosticKind::Parse);
    assert_eq!(error.offset, source.len());
    assert_eq!(error.line, 2);
}

#[test]
fn validation_uses_the_narrowest_author_span_as_surface_did_before_extraction() {
    let source = "//中文\nabcdefghijklmnop";
    assert_eq!(
        narrowest_offset(
            source,
            [
                naga::Span::new(0, source.len() as u32),
                naga::Span::new(9, 12)
            ]
            .into_iter()
        ),
        9
    );
}

#[test]
fn entry_argument_error_uses_its_unused_name_span_instead_of_an_earlier_shared_type() {
    let source = "// 中文前缀\nstruct Settings { padding:vec3<u32> }\n@compute @workgroup_size(1)\nfn reverse_words(@builtin(position) bad_position:vec3<u32>) {}";
    let error =
        compile_shader_module(source, "中文目录/入口.wgsl", &Default::default()).unwrap_err();
    assert_eq!(error.kind, ShaderModuleDiagnosticKind::Validation);
    assert_eq!(error.offset, source.find("bad_position").unwrap());
    assert_eq!(
        error.line,
        source
            .lines()
            .position(|line| line.starts_with("fn reverse_words"))
            .unwrap()
            + 1
    );
    assert_eq!(error.filename, "中文目录/入口.wgsl");
}

#[test]
fn parameter_context_selects_the_actual_entry_and_argument_index() {
    let source = r#"// 共享类型不可覆盖入口上下文
struct Settings { padding:vec3<u32> }
@compute @workgroup_size(1) fn valid_entry(@builtin(global_invocation_id) id:vec3<u32>) {}
@compute @workgroup_size(1)
fn broken_entry(@builtin(local_invocation_index) lane:u32,@builtin(position) bad_position:vec3<u32>) {}
"#;
    let error = compile_shader_module(source, "multiple.wgsl", &Default::default()).unwrap_err();
    assert_eq!(error.kind, ShaderModuleDiagnosticKind::Validation);
    assert_eq!(error.offset, source.find("bad_position").unwrap());
    assert_eq!(
        error.line,
        source
            .lines()
            .position(|line| line.starts_with("fn broken_entry"))
            .unwrap()
            + 1
    );
}
