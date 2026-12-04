//! 有界Python语法解析，使用RustPython现成解析器，不实现第二套Python词法。
use super::XslDiagnostic;
use rustpython_parser::{Mode, Tok, ast, lexer, parse_tokens};

pub(super) fn parse(source: &str, filename: &str) -> Result<ast::Suite, XslDiagnostic> {
    let error = |offset, message| XslDiagnostic::at(source, filename, offset, message);
    if source.len() > super::MAX_SOURCE_BYTES {
        return Err(error(0, "源码超过64KiB编译预算".into()));
    }
    let mut tokens = Vec::new();
    let mut nesting = 0usize;
    for result in lexer::lex(source, Mode::Module) {
        let (token, range) =
            result.map_err(|e| error(e.location.to_usize(), format!("词法错误: {}", e.error)))?;
        match token {
            Tok::Lpar | Tok::Lsqb | Tok::Lbrace | Tok::Indent => nesting += 1,
            Tok::Rpar | Tok::Rsqb | Tok::Rbrace | Tok::Dedent => {
                nesting = nesting.saturating_sub(1)
            }
            _ => (),
        }
        if tokens.len() >= 8192 || nesting > 64 {
            return Err(error(
                range.start().to_usize(),
                "语法层级或词法数量超过编译预算".into(),
            ));
        }
        tokens.push(Ok((token, range)));
    }
    match parse_tokens(tokens, Mode::Module, filename)
        .map_err(|e| error(e.offset.to_usize(), format!("语法错误: {}", e.error)))?
    {
        ast::Mod::Module(module) => Ok(module.body),
        _ => Err(error(0, "需要Python模块".into())),
    }
}
