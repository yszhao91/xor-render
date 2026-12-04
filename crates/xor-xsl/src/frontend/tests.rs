//! Rust/TS预留只更换前端，仍须经过共同类型、资源、预算与Naga验证。
use super::*;
use crate::{XslDiagnostic, XslLanguage};

struct ReservedFrontend {
    language: XslLanguage,
    wgsl: String,
}
impl ShaderFrontend for ReservedFrontend {
    fn language(&self) -> XslLanguage {
        self.language
    }
    fn lower(&self, _: &str, _: &str) -> Result<LoweredShader, XslDiagnostic> {
        Ok(LoweredShader {
            interface: Default::default(),
            wgsl: self.wgsl.clone(),
            origins: vec![],
        })
    }
}
const SIMPLE: &str = "fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {var r=XorSurface();r.roughness=p.roughness;r.connected=4u;return r;}";

#[test]
fn adjacent_generated_ranges_map_line_start_to_next_author_statement() {
    let author = "first\nsecond\n";
    let lowered = LoweredShader {
        interface: Default::default(),
        wgsl: "a\nsecond generated line\n".into(),
        origins: vec![
            GeneratedOrigin {
                generated_start: 0,
                generated_end: 2,
                source_start: 0,
                standard: false,
            },
            GeneratedOrigin {
                generated_start: 2,
                generated_end: 24,
                source_start: 6,
                standard: false,
            },
        ],
    };
    let diagnostic = crate::native_wgsl::NativeWgslDiagnostic {
        filename: "generated".into(),
        line: 2,
        column: 1,
        kind: crate::native_wgsl::NativeWgslDiagnosticKind::Validation,
        message: "类型".into(),
    };
    let mapped = super::source_map::remap(&lowered, author, "source.xsl", diagnostic);
    assert_eq!((mapped.line, mapped.column), (2, 1));
}

#[test]
fn reserved_languages_share_exact_backend_and_cannot_bypass_validation() {
    for (language, name) in [(XslLanguage::Rust, "rust"), (XslLanguage::TypeScript, "ts")] {
        let source = format!("// xsl-language: {name}\nreserved author source");
        let valid = ReservedFrontend {
            language,
            wgsl: SIMPLE.into(),
        };
        let program = compile_with_frontend(&valid, &source, "接口.xsl").unwrap();
        assert_eq!(program.as_wgsl().unwrap().author_source(), SIMPLE);
        assert!(
            compile_xsl(&source, "接口.xsl").is_err(),
            "未实现前端不能伪装可用"
        );
        let invalid = ReservedFrontend {
            language,
            wgsl: SIMPLE.replace("r.roughness=p.roughness", "r.roughness=true"),
        };
        assert!(compile_with_frontend(&invalid, &source, "接口.xsl").is_err());
    }
}

#[test]
fn source_language_must_match_frontend_and_unknown_language_is_rejected() {
    let frontend = ReservedFrontend {
        language: XslLanguage::Rust,
        wgsl: SIMPLE.into(),
    };
    assert!(compile_with_frontend(&frontend, "def material(): pass", "a.xsl").is_err());
    assert!(compile_xsl("# xsl-language: ruby\ndef material(): pass", "a.xsl").is_err());
}

#[test]
fn source_map_rejects_out_of_bounds_and_unicode_split_offsets() {
    let mut lowered = LoweredShader {
        interface: Default::default(),
        wgsl: "中文".into(),
        origins: vec![GeneratedOrigin {
            generated_start: 1,
            generated_end: 3,
            source_start: 0,
            standard: false,
        }],
    };
    assert!(super::source_map::validate(&lowered.wgsl, &lowered.origins, "中文", "a.xsl").is_err());
    lowered.origins[0].generated_start = 0;
    lowered.origins[0].source_start = 1;
    assert!(super::source_map::validate(&lowered.wgsl, &lowered.origins, "中文", "a.xsl").is_err());
    lowered.origins[0].source_start = 0;
    lowered.origins[0].generated_end = 99;
    assert!(super::source_map::validate(&lowered.wgsl, &lowered.origins, "中文", "a.xsl").is_err());
}

#[test]
fn generated_diagnostic_maps_to_unicode_author_line_and_column() {
    let author = "# 位置\ndef material():\n    bad = True\n";
    let generated = "fn 错误() {}\n";
    let lowered = LoweredShader {
        interface: Default::default(),
        wgsl: generated.into(),
        origins: vec![GeneratedOrigin {
            generated_start: 0,
            generated_end: generated.len(),
            source_start: author.find("bad").unwrap(),
            standard: false,
        }],
    };
    let diagnostic = crate::native_wgsl::NativeWgslDiagnostic {
        filename: "generated.wgsl".into(),
        line: 1,
        column: 4,
        kind: crate::native_wgsl::NativeWgslDiagnosticKind::Validation,
        message: "类型不匹配".into(),
    };
    let mapped = super::source_map::remap(&lowered, author, "材质.xsl", diagnostic);
    assert_eq!((mapped.line, mapped.column), (3, 5));
    assert_eq!(mapped.filename, "材质.xsl");
}
