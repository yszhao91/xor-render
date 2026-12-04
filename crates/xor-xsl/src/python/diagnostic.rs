//! XSL源码诊断保留文件、Unicode字符行列；Python AST偏移按UTF8字节换算。
use serde::Serialize;
use std::fmt;

/// 面向编辑器/CLI的有位置编译错误，行列从1开始。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct XslDiagnostic {
    pub filename: String,
    pub line: usize,
    pub column: usize,
    pub message: String,
}
impl XslDiagnostic {
    pub(crate) fn at(
        source: &str,
        filename: &str,
        offset: usize,
        message: impl Into<String>,
    ) -> Self {
        let mut end = offset.min(source.len());
        while !source.is_char_boundary(end) {
            end -= 1;
        }
        let prefix = &source[..end];
        Self {
            filename: filename.into(),
            line: prefix.bytes().filter(|b| *b == b'\n').count() + 1,
            column: prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1,
            message: message.into(),
        }
    }
}
impl fmt::Display for XslDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{}: XSL {}",
            self.filename, self.line, self.column, self.message
        )
    }
}
impl std::error::Error for XslDiagnostic {}
