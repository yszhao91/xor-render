//! 真实独立消费者读取库实现。库符号、实际 stage 与错误来源各自可验。
use super::*;

const LIB: &str = "// 中文作者\nfn helper(value:u32)->u32 { return value * 3u; }\nfn triple(value:u32)->u32 { return helper(value) + 7u; }\nfn other(value:u32)->u32 { return value; }";
const BODY: &str = "fn imported(value:u32)->u32 { return value + 9009u; }\n@group(0) @binding(0) var<storage,read_write> output:array<u32>;\n@compute @workgroup_size(1) fn main() { output[0]=imported(output[0]); }";
const IMPORT: ShaderLibraryImport<'static> = ShaderLibraryImport {
    placeholder: "imported",
    export: "triple",
};

#[test]
fn explicit_library_identity_and_signature_have_the_author_location() {
    let options = ShaderModuleOptions::default();
    assert!(compile_shader_module(LIB, "库.wgsl", &options).is_err());
    let one = compile_shader_library(LIB, "库.wgsl", &["triple"], &options).unwrap();
    let two = compile_shader_library(LIB, "同源.wgsl", &["other", "triple"], &options).unwrap();
    let reverse =
        compile_shader_library(LIB, "另一个文件.wgsl", &["triple", "other"], &options).unwrap();
    let export = &one.exports()[0];
    assert_eq!(
        (&export.name[..], export.line, export.column),
        ("triple", 3, 1)
    );
    assert_eq!(export.arguments, vec![export.result]);
    assert_eq!(export.result.scalar.kind, ShaderScalarKind::Uint);
    assert_eq!((export.result.scalar.width, export.result.lanes), (4, 1));
    assert_ne!(one.digest(), two.digest());
    assert_eq!(two.digest(), reverse.digest());
    assert_eq!(two.exports(), reverse.exports());
}

#[test]
fn linked_consumer_specializes_the_reachable_library_closure() {
    let options = ShaderModuleOptions::default();
    let library = compile_shader_library(LIB, "库.wgsl", &["triple"], &options).unwrap();
    let linked = link_shader_library(BODY, "消费者.wgsl", &library, &[IMPORT], &options).unwrap();
    assert_eq!(linked.reflection().entries.len(), 1);
    let stage = specialize_shader_stage(&linked, "main", &[], Default::default()).unwrap();
    assert_eq!(stage.stage(), ShaderModuleStage::Compute);
    assert_eq!(stage.reflection().entries[0].resources.len(), 1);
    assert!(!linked.source().contains("9009"));
    let ir = stage.naga29_module();
    assert_eq!(ir.functions.len(), 2, "真实导出与其helper均可达");
    assert!(
        ir.functions
            .iter()
            .any(
                |(_, function)| function.expressions.iter().any(|(_, expression)| matches!(
                    expression,
                    naga::Expression::Literal(naga::Literal::U32(7))
                ))
            )
    );
}

#[test]
fn invalid_exports_unbound_names_and_signature_mismatch_are_rejected() {
    let options = ShaderModuleOptions::default();
    for names in [&[][..], &["triple", "triple"], &["missing"]] {
        assert_eq!(
            compile_shader_library(LIB, "库.wgsl", names, &options)
                .unwrap_err()
                .kind,
            ShaderModuleDiagnosticKind::Reflection
        );
    }
    let bad = "var<private> state:u32; fn inspect()->u32 { return state; }";
    assert_eq!(
        compile_shader_library(bad, "库.wgsl", &["inspect"], &options)
            .unwrap_err()
            .kind,
        ShaderModuleDiagnosticKind::Unsupported
    );
    let library = compile_shader_library(LIB, "库.wgsl", &["triple"], &options).unwrap();
    let missing = ShaderLibraryImport {
        export: "helper",
        ..IMPORT
    };
    let error =
        link_shader_library(BODY, "消费者.wgsl", &library, &[missing], &options).unwrap_err();
    assert_eq!(error.filename, "消费者.wgsl");
    assert!(error.message.contains("未显式导出"));
    let bad = BODY
        .replace("imported(value:u32)", "imported(value:i32)")
        .replace("value + 9009u", "u32(value) + 9009u")
        .replace("imported(output[0])", "imported(i32(output[0]))");
    assert!(
        link_shader_library(&bad, "消费者.wgsl", &library, &[IMPORT], &options)
            .unwrap_err()
            .message
            .contains("签名")
    );
}

#[test]
fn project_compute_entry_requires_a_real_reachable_import() {
    let options = ShaderModuleOptions::default();
    let library = compile_shader_library(LIB, "库.wgsl", &["triple"], &options).unwrap();
    let check = |source: &str, entry: &str| {
        link_shader_library_compute_entry(
            source,
            "消费者.wgsl",
            entry,
            &library,
            &[IMPORT],
            &options,
        )
    };
    let indirect = BODY
        .replace("imported(output[0])", "helper(output[0])")
        .replace(
            "@group",
            "fn helper(value:u32)->u32 { return imported(value); }\n@group",
        );
    let linked = check(&indirect, "main").unwrap();
    assert_eq!(linked.reflection().entries[0].name, "main");
    assert!(!linked.source().contains("9009"));
    let unused = BODY.replace("imported(output[0])", "11u");
    let error = check(&unused, "main").unwrap_err();
    assert_eq!(error.kind, ShaderModuleDiagnosticKind::Reflection);
    assert!(error.message.contains("调用闭包"));
    assert_eq!(error.line, 1);
    assert!(link_shader_library(&unused, "消费者.wgsl", &library, &[IMPORT], &options).is_ok());
    assert_eq!(
        check(BODY, "other").unwrap_err().kind,
        ShaderModuleDiagnosticKind::Stage
    );

    let fragment = "fn imported(value:u32)->u32 { return value; }\n@fragment fn main()->@location(0) u32 { return imported(11u); }";
    assert_eq!(
        check(fragment, "main").unwrap_err().kind,
        ShaderModuleDiagnosticKind::Stage
    );
}

#[test]
fn replaced_placeholder_body_does_not_create_a_second_dependency() {
    let options = ShaderModuleOptions::default();
    let library = compile_shader_library(LIB, "库.wgsl", &["triple", "other"], &options).unwrap();
    let source = BODY.replace(
        "fn imported(value:u32)->u32 { return value + 9009u; }",
        "fn decoy(value:u32)->u32 { return value; }\nfn imported(value:u32)->u32 { return decoy(value); }",
    );
    let extra = ShaderLibraryImport {
        placeholder: "decoy",
        export: "other",
    };
    let error = link_shader_library_compute_entry(
        &source,
        "消费者.wgsl",
        "main",
        &library,
        &[IMPORT, extra],
        &options,
    )
    .unwrap_err();
    assert_eq!(error.kind, ShaderModuleDiagnosticKind::Reflection);
    assert!(error.message.contains("decoy"));
}
