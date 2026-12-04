//! 内置模板是可读XSL源，与用户函数共用一个解析/编译实现。
use super::{XslDiagnostic, parser};
use rustpython_parser::ast;
use std::sync::OnceLock;
pub(super) const SOURCE: &str = include_str!("standard.xsl");
pub(super) fn library() -> Result<&'static ast::Suite, XslDiagnostic> {
    static LIBRARY: OnceLock<Result<ast::Suite, XslDiagnostic>> = OnceLock::new();
    LIBRARY
        .get_or_init(|| parser::parse(SOURCE, "<xsl.standard>"))
        .as_ref()
        .map_err(Clone::clone)
}
/// 返回当前真正可调用的标准函数；待实现规划不混入此目录。
pub fn standard_functions() -> Result<Vec<String>, XslDiagnostic> {
    Ok(library()?
        .iter()
        .filter_map(|s| match s {
            ast::Stmt::FunctionDef(f) => Some(f.name.to_string()),
            _ => None,
        })
        .collect())
}
