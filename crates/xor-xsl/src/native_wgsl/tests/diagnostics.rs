//! 多行中文作者负控按用户看到的源码行号验收，而非复制span换算实现。
use super::*;

#[test]
fn reserved_abi_collision_points_at_original_chinese_author_source() {
    let diagnostic = error("// 中文作者声明\n\nstruct XorSurface { value:f32 }\n");
    assert_eq!(diagnostic.kind, NativeWgslDiagnosticKind::Parse);
    assert_eq!(diagnostic.line, 3);
    assert!(diagnostic.column > 1);
    assert!(diagnostic.message.contains("XorSurface"), "{diagnostic}");
}

#[test]
fn wrong_binding_points_at_authored_resource_declaration() {
    let source =
        format!("// 中文作者资源\n\n@group(1) @binding(9) var image:texture_2d<f32>;\n{SIMPLE}");
    let diagnostic = error(&source);
    assert_eq!(diagnostic.kind, NativeWgslDiagnosticKind::Resource);
    assert_eq!(diagnostic.line, 3);
    assert!(diagnostic.message.contains("授权"));
}

#[test]
fn wrong_signature_points_at_authored_function() {
    let diagnostic = error("// 中文作者\n\nfn material()->f32 {return 1.0;}");
    assert_eq!(diagnostic.kind, NativeWgslDiagnosticKind::Signature);
    assert_eq!(diagnostic.line, 3);
    assert!(diagnostic.message.contains("XorSurfaceInput"));
}

#[test]
fn implicit_derivative_points_at_expression_line() {
    let source = r#"// 中文作者

fn material(
    input: XorSurfaceInput,
    p: XorMaterialParameters,
) -> XorSurface {
    var r = XorSurface();
    if input.uv0.x > 0.0 { r.roughness = dpdx(p.roughness); }
    return r;
}"#;
    let diagnostic = error(source);
    assert_eq!(diagnostic.kind, NativeWgslDiagnosticKind::Validation);
    assert_eq!(diagnostic.line, 8);
    assert!(diagnostic.column > 4);
}

#[test]
fn naga_type_error_points_at_assignment_and_keeps_inner_cause() {
    let source = r#"// 中文作者

fn material(
    input: XorSurfaceInput,
    p: XorMaterialParameters,
) -> XorSurface {
    var r = XorSurface();
    r.roughness = vec2<f32>(1.0, 2.0);
    return r;
}"#;
    let diagnostic = error(source);
    assert_eq!(diagnostic.kind, NativeWgslDiagnosticKind::Validation);
    assert_eq!(diagnostic.line, 8);
    assert!(
        diagnostic.message.contains("doesn't match the type stored"),
        "{diagnostic}"
    );
    assert!(diagnostic.message.contains("material"), "{diagnostic}");
}
