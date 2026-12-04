//! 公开Python入口与可扩展前端共用后端，语言声明和Unicode诊断不退化。
use super::*;
#[test]
fn public_python_api_matches_common_typed_program_and_identity() {
    let source = "def material():\n    return surface(base_color=vec3(0.2))\n";
    let direct = compile_python(source, "surface.xsl").unwrap();
    let common = crate::compile_xsl(source, "surface.xsl").unwrap();
    assert_eq!(direct.digest(), common.digest());
    assert!(direct.as_graph().is_none());
    assert!(
        direct
            .as_wgsl()
            .unwrap()
            .emission()
            .unwrap()
            .source
            .contains("fn ")
    );
    assert_ne!(
        compiler_fingerprint(),
        crate::native_wgsl::compiler_fingerprint()
    );
}
#[test]
fn language_selection_never_reinterprets_rust_or_ts_as_python() {
    assert_eq!(
        source_language("def material(): pass").unwrap(),
        XslLanguage::Python
    );
    assert_eq!(
        source_language("// xsl-language: ts\n").unwrap(),
        XslLanguage::TypeScript
    );
    assert_eq!(
        source_language("// xsl-language: rust\n")
            .unwrap()
            .editor_id(),
        "rust"
    );
    assert!(
        compile_python("// xsl-language: rust\n", "a.xsl")
            .unwrap_err()
            .message
            .contains("尚未接通")
    );
    assert!(
        crate::compile_xsl("// xsl-language: ts\n", "a.xsl")
            .unwrap_err()
            .message
            .contains("尚未安装")
    );
    assert!(source_language("# xsl-language: ruby\n").is_err());
}
#[test]
fn source_diagnostics_keep_unicode_filename_line_and_column() {
    let error = compile_python(
        "# 中文\ndef material():\n    return surface(roughness=未定义)",
        "位置.xsl",
    )
    .unwrap_err();
    assert_eq!(error.filename, "位置.xsl");
    assert_eq!(error.line, 3);
    assert!(error.column > 1);
    assert!(error.to_string().starts_with("位置.xsl:3:"));
}
