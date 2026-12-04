//! 不支持的remap域必须明确拒绝；不让目标或布局错误变成静默stub成功。
use super::*;

#[test]
fn incompatible_arity_argument_and_result_are_rejected_before_redirect_zip() {
    for author in [
        "fn authored_value(x:f32,y:f32)->vec4<f32>{return vec4<f32>(x+y);}",
        "fn authored_value(x:u32)->vec4<f32>{return vec4<f32>(f32(x));}",
        "fn authored_value(x:f32)->f32{return x;}",
    ] {
        let error = linked_probe(author, HOST, Default::default()).unwrap_err();
        assert_eq!(error.kind, Kind::Stage);
        assert!(error.message.contains("arity"));
    }
}

#[test]
fn pending_array_and_diagnostic_scope_are_explicitly_unsupported() {
    for (author, needle) in [
        (
            "override COUNT:u32=2u; var<workgroup> cells:array<u32,COUNT>; fn authored_value(x:f32)->vec4<f32>{return vec4<f32>(x);}",
            "Pending",
        ),
        (
            "diagnostic(off,derivative_uniformity); fn authored_value(x:f32)->vec4<f32>{return vec4<f32>(x);}",
            "diagnostic",
        ),
    ] {
        let error = linked_probe(author, HOST, Default::default()).unwrap_err();
        assert_eq!(error.kind, Kind::Unsupported, "{error}");
        assert!(error.message.contains(needle), "{error}");
    }
}

#[test]
fn source_and_joint_ir_budgets_precede_link_allocations() {
    let quota = ShaderModuleLimits {
        max_source_bytes: AUTHOR.len() - 1,
        ..Default::default()
    };
    assert_eq!(
        linked_probe(AUTHOR, HOST, quota).unwrap_err().kind,
        Kind::Budget
    );
    let parse = |source| {
        crate::shader_module::naga_core::parse(source, naga::valid::Capabilities::empty()).unwrap()
    };
    let quota = ShaderModuleLimits {
        max_ir_items: crate::shader_module::ir::ir_items(&parse(AUTHOR))
            .max(crate::shader_module::ir::ir_items(&parse(HOST))),
        ..Default::default()
    };
    let error = linked_probe(AUTHOR, HOST, quota).unwrap_err();
    assert_eq!(error.kind, Kind::Budget);
    assert!(error.message.contains("联合IR"));
}

#[test]
fn malformed_source_keeps_original_author_filename_and_utf8_position() {
    let error = linked_probe(
        "// 中文来源
fn authored_value( {",
        HOST,
        Default::default(),
    )
    .unwrap_err();
    assert_eq!(error.kind, Kind::Parse);
    assert_eq!(error.filename, "作者微验证.wgsl");
    assert_eq!(error.line, 2);
}
