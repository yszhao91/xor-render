//! 只对已由Naga解析的struct Span投影标点/名称/属性范围；不解析类型或解释表达式。
use super::LayoutError;
use std::ops::Range;

#[derive(Clone, Debug)]
pub(super) struct Token(pub Range<usize>);
impl Token {
    pub fn text<'a>(&self, source: &'a str) -> &'a str {
        &source[self.0.clone()]
    }
}

pub(super) fn scan(
    source: &str,
    span: Range<usize>,
    max: usize,
) -> Result<Vec<Token>, LayoutError> {
    let text = source
        .get(span.clone())
        .ok_or("struct Span无效或拆断UTF8")?;
    let mut tokens = Vec::new();
    let mut i = 0usize;
    let bytes = text.as_bytes();
    while i < bytes.len() {
        let ch = text[i..].chars().next().ok_or("布局token缺少UTF8字符")?;
        if ch.is_whitespace() {
            i += ch.len_utf8();
            continue;
        }
        if bytes[i..].starts_with(b"//") {
            i += text[i..].find('\n').unwrap_or(text.len() - i);
            continue;
        }
        if bytes[i..].starts_with(b"/*") {
            let mut depth = 1usize;
            i += 2;
            while i < bytes.len() && depth > 0 {
                if bytes[i..].starts_with(b"/*") {
                    depth += 1;
                    i += 2;
                } else if bytes[i..].starts_with(b"*/") {
                    depth -= 1;
                    i += 2;
                } else {
                    i += text[i..].chars().next().ok_or("注释字符缺失")?.len_utf8();
                }
            }
            if depth != 0 {
                return Err("已解析struct的注释边界不完整".into());
            }
            continue;
        }
        let start = i;
        if punctuation(ch) {
            i += ch.len_utf8();
        } else {
            while i < bytes.len() {
                let next = text[i..].chars().next().ok_or("布局token字符缺失")?;
                if next.is_whitespace() || punctuation(next) {
                    break;
                }
                i += next.len_utf8();
            }
        }
        if tokens.len() >= max {
            return Err(LayoutError::Budget("布局来源token超过独立额度".into()));
        }
        tokens
            .try_reserve(1)
            .map_err(|_| LayoutError::Budget("布局来源token分配失败".into()))?;
        tokens.push(Token(span.start + start..span.start + i));
    }
    Ok(tokens)
}

fn punctuation(ch: char) -> bool {
    matches!(
        ch,
        '@' | '('
            | ')'
            | '{'
            | '}'
            | '['
            | ']'
            | ':'
            | ','
            | ';'
            | '<'
            | '>'
            | '.'
            | '+'
            | '-'
            | '*'
            | '/'
            | '%'
            | '&'
            | '|'
            | '^'
            | '!'
            | '~'
            | '='
    )
}

/// 返回属性名、括号内真实byte范围和下一个token；括号由已有语法保证平衡。
pub(super) fn attribute<'a>(
    source: &'a str,
    tokens: &[Token],
    start: usize,
) -> Result<(&'a str, Range<usize>, usize), LayoutError> {
    let name = tokens.get(start + 1).ok_or("属性缺少名称")?.text(source);
    if tokens.get(start + 2).map(|t| t.text(source)) != Some("(") {
        // 无参数的@must_use等不应误吞后续成员。
        return Ok((name, 0..0, start + 2));
    }
    let begin = tokens[start + 2].0.end;
    let mut depth = 1usize;
    let mut i = start + 3;
    while let Some(token) = tokens.get(i) {
        match token.text(source) {
            "(" => depth += 1,
            ")" => depth -= 1,
            _ => (),
        }
        if depth == 0 {
            return Ok((name, begin..token.0.start, i + 1));
        }
        i += 1;
    }
    Err("属性括号超出原struct Span".into())
}
