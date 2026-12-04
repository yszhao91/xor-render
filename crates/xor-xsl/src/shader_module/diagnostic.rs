//! UTF-8来源定位与因果链共用原算法，Surface仍保自身错误类型和错误顺序。
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderModuleDiagnosticKind {
    /// 合法作者程序超出当前适配/导出能力，不代表原程序语法或验证非法。
    Unsupported,
    Budget,
    Target,
    Parse,
    Validation,
    Stage,
    Reflection,
}

/// 行列从1开始，列按Unicode字符；offset是已夹到UTF-8边界的原源字节位置。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShaderModuleDiagnostic {
    pub filename: String,
    pub line: usize,
    pub column: usize,
    pub offset: usize,
    pub kind: ShaderModuleDiagnosticKind,
    pub message: String,
}
impl ShaderModuleDiagnostic {
    pub(crate) fn at(
        source: &str,
        filename: &str,
        offset: usize,
        kind: ShaderModuleDiagnosticKind,
        message: impl Into<String>,
    ) -> Self {
        let (offset, line, column) = source_position(source, offset);
        Self {
            filename: filename.into(),
            line,
            column,
            offset,
            kind,
            message: message.into(),
        }
    }
}
impl fmt::Display for ShaderModuleDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{}: WGSL {:?}: {}",
            self.filename, self.line, self.column, self.kind, self.message
        )
    }
}
impl std::error::Error for ShaderModuleDiagnostic {}

pub(crate) fn source_position(source: &str, offset: usize) -> (usize, usize, usize) {
    let mut end = offset.min(source.len());
    while !source.is_char_boundary(end) {
        end -= 1;
    }
    let prefix = &source[..end];
    (
        end,
        prefix.bytes().filter(|b| *b == b'\n').count() + 1,
        prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1,
    )
}

pub(crate) fn cause_chain(error: &(dyn std::error::Error + 'static)) -> String {
    let mut message = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        message.push_str(": ");
        message.push_str(&error.to_string());
        cause = error.source();
    }
    message
}

pub(crate) fn narrowest_offset(source: &str, spans: impl Iterator<Item = naga::Span>) -> usize {
    narrowest_author_offset(source, spans).unwrap_or(0)
}

fn narrowest_author_offset(source: &str, spans: impl Iterator<Item = naga::Span>) -> Option<usize> {
    spans
        .filter_map(|span| span.to_range())
        .filter(|range| range.start < source.len())
        .min_by_key(|range| range.len())
        .map(|range| range.start)
}

pub(crate) fn parse_error_offset(source: &str, error: &naga::front::wgsl::ParseError) -> usize {
    narrowest_author_offset(source, error.labels().map(|(span, _)| span))
        .or_else(|| {
            error
                .labels()
                .find_map(|(span, _)| span.to_range())
                .map(|range| range.start)
        })
        .unwrap_or(0)
}

/// Entry参数错误属于实际入口声明，不能误定位到Naga去重后共享类型的首次定义。
/// 仅此结构化错误优先真实FunctionArgument跨度，其它错误保原最窄span规则。
pub(super) fn validation_offset(
    source: &str,
    module: &naga::Module,
    error: &naga::WithSpan<naga::valid::ValidationError>,
) -> usize {
    if let naga::valid::ValidationError::EntryPoint {
        stage,name,source:naga::valid::EntryPointError::Argument(index,_),
    }=error.as_inner()
        && let Some(entry)=module.entry_points.iter().find(|entry| entry.stage==*stage && entry.name==*name)
        && let Some(offset)=entry.function.expressions.iter().find_map(|(handle,expression)| {
            if !matches!(expression,naga::Expression::FunctionArgument(argument) if argument==index) {return None;}
            entry.function.expressions.get_span(handle).to_range()
                .filter(|range| range.start<source.len() && range.end<=source.len())
                .map(|range|range.start)
        })
    {
        return offset;
    }
    narrowest_offset(source, error.spans().map(|(span, _)| *span))
}
