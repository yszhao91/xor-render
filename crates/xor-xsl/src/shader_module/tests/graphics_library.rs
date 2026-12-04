//! 图形库绑定保留同源的两个入口，并核对真实阶段调用范围。
use super::*;

const LIBRARY: &str = include_str!("graphics_library/library.wgsl");
const CONSUMER: &str = include_str!("graphics_library/consumer.wgsl");
const IMPORTS: [ShaderLibraryImport<'_>; 1] = [ShaderLibraryImport {
    placeholder: "imported",
    export: "tint",
}];

fn link_stage(
    source: &str,
    entry: &str,
    stage: ShaderLibraryEntryStage,
    imports: &[ShaderLibraryImport<'_>],
) -> Result<std::sync::Arc<CompiledShaderModule>, ShaderModuleDiagnostic> {
    let options = ShaderModuleOptions::default();
    let library = compile_shader_library(LIBRARY, "库.wgsl", &["tint"], &options).unwrap();
    link_shader_libraries_entry(
        source,
        "图形.wgsl",
        entry,
        stage,
        &[ShaderLibraryBindings {
            library: &library,
            imports,
        }],
        &options,
    )
}

fn link(
    source: &str,
    entry: &str,
    imports: &[ShaderLibraryImport<'_>],
) -> Result<std::sync::Arc<CompiledShaderModule>, ShaderModuleDiagnostic> {
    link_stage(source, entry, ShaderLibraryEntryStage::Fragment, imports)
}

#[test]
fn fragment_binding_preserves_complete_graphics_stage_and_bindings() {
    let program = link(CONSUMER, "fs7_", &IMPORTS).unwrap();
    let stages = &program.reflection().entries;
    assert_eq!(stages.len(), 2);
    for (name, kind) in [
        ("vs9_", ShaderModuleStage::Vertex),
        ("fs7_", ShaderModuleStage::Fragment),
    ] {
        let stage = specialize_shader_stage(&program, name, &[], Default::default()).unwrap();
        assert_eq!(stage.stage(), kind);
        let ir = stage.naga29_module();
        let mut calls = 0;
        super::super::control_flow::visit(&ir.entry_points[0].function.body, |statement| {
            if matches!(statement, naga::Statement::Call { .. }) {
                calls += 1;
            }
        });
        assert_eq!(calls, usize::from(kind == ShaderModuleStage::Fragment));
    }
    assert!(!program.source().contains("fn imported("));
}

#[test]
fn rejects_missing_companion_cross_stage_and_wrong_types() {
    let single = CONSUMER.replace(
        "@vertex\nfn vs9_(@builtin(vertex_index) index: u32) -> Interstage {\n    let p = array<vec2f, 3>(vec2f(-1.0, -1.0), vec2f(3.0, -1.0), vec2f(-1.0, 3.0));\n    return Interstage(vec4f(p[index], 0.0, 1.0), 11u);\n}\n",
        "",
    );
    assert_eq!(
        link(&single, "fs7_", &IMPORTS).unwrap_err().kind,
        ShaderModuleDiagnosticKind::Stage
    );
    assert_eq!(
        link(CONSUMER, "vs9_", &IMPORTS).unwrap_err().kind,
        ShaderModuleDiagnosticKind::Stage
    );

    let shared = CONSUMER.replace("), 11u);", "), u32(imported(index).x));");
    let crossed = link(&shared, "fs7_", &IMPORTS).unwrap_err();
    assert_eq!(crossed.kind, ShaderModuleDiagnosticKind::Reflection);
    assert_eq!((&*crossed.filename, crossed.line), ("图形.wgsl", 6));
    assert!(crossed.message.contains("未绑定阶段"));
    assert!(crossed.message.contains("vs9_"));

    let mismatched = CONSUMER
        .replace("imported(word: u32)", "imported(word: i32)")
        .replace("word & 1u", "word & 1")
        .replace(
            "imported(value.seed + pix.x + pix.y)",
            "imported(i32(value.seed + pix.x + pix.y))",
        );
    let error = link(&mismatched, "fs7_", &IMPORTS).unwrap_err();
    assert_eq!(error.kind, ShaderModuleDiagnosticKind::Stage);
    assert_eq!((&*error.filename, error.line), ("图形.wgsl", 6));
    assert!(error.message.contains("签名"));
}

#[test]
fn vertex_binding_reaches_only_the_selected_vertex_entry() {
    let stage = ShaderLibraryEntryStage::Vertex;
    let s = CONSUMER
        .replace("vec4f(p[index],", "vec4f(p[index] + imported(index).xy,")
        .replace(
            "return imported(value.seed + pix.x + pix.y);",
            "return vec4f(f32(value.seed + pix.x + pix.y));",
        );
    let program = link_stage(&s, "vs9_", stage, &IMPORTS).unwrap();
    let vertex = specialize_shader_stage(&program, "vs9_", &[], Default::default()).unwrap();
    let fragment = specialize_shader_stage(&program, "fs7_", &[], Default::default()).unwrap();
    assert_eq!(vertex.stage(), ShaderModuleStage::Vertex);
    assert_eq!(fragment.stage(), ShaderModuleStage::Fragment);
    assert!(!program.source().contains("fn imported("));

    let wrong_stage = link_stage(&s, "fs7_", stage, &IMPORTS).unwrap_err();
    assert_eq!(wrong_stage.kind, ShaderModuleDiagnosticKind::Stage);
    assert!(wrong_stage.message.contains("Vertex"));
    let crossed = s.replace(
        "return vec4f(f32(value.seed + pix.x + pix.y));",
        "return imported(value.seed + pix.x + pix.y);",
    );
    let error = link_stage(&crossed, "vs9_", stage, &IMPORTS).unwrap_err();
    assert_eq!(error.kind, ShaderModuleDiagnosticKind::Reflection);
    assert_eq!((&*error.filename, error.line), ("图形.wgsl", 6));
    assert!(error.message.contains("未绑定阶段"));
    assert!(error.message.contains("fs7_"));
}
