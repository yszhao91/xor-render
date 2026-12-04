//! 唯一XSL语言目录；缺省Python，声明同时服务编辑器显示与冷编译准入。
use serde::{Deserialize, Serialize};

/// 用户定义的XSL宿主语言，语言名不构成编译能力已实现的证明。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum XslLanguage {
    #[default]
    Python,
    Rust,
    TypeScript,
}
impl XslLanguage {
    /// 原Monaco内置语言ID。
    pub const fn editor_id(self) -> &'static str {
        match self {
            Self::Python => "python",
            Self::Rust => "rust",
            Self::TypeScript => "typescript",
        }
    }
}

/// 首个非空行可为`# xsl-language: python`或`// xsl-language: rust/typescript`。
/// 未明确定义时Python；未知声明报错，不能静默换语言。
pub fn source_language(source: &str) -> Result<XslLanguage, String> {
    let first = source
        .trim_start_matches('\u{feff}')
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();
    let comment = first
        .strip_prefix('#')
        .or_else(|| first.strip_prefix("//"))
        .unwrap_or("")
        .trim();
    let Some(value) = comment.strip_prefix("xsl-language:") else {
        return Ok(XslLanguage::Python);
    };
    match value.trim().to_ascii_lowercase().as_str() {
        "python" => Ok(XslLanguage::Python),
        "rust" => Ok(XslLanguage::Rust),
        "typescript" | "ts" => Ok(XslLanguage::TypeScript),
        _ => Err(format!("未知XSL语言声明: {}", value.trim())),
    }
}
