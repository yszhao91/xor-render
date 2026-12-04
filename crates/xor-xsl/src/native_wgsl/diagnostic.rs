//! 所有位置映射回原作者UTF-8源码；行列使用Unicode字符且从1开始。
use std::fmt;

/// 机器可区分的原生编译失败阶段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeWgslDiagnosticKind {
    Budget,
    Parse,
    Signature,
    Resource,
    Stage,
    Validation,
    Emission,
}

/// 原生模块编译诊断；没有GPU成功或失败的含义。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeWgslDiagnostic {
    pub filename: String,
    pub line: usize,
    pub column: usize,
    pub kind: NativeWgslDiagnosticKind,
    pub message: String,
}
impl NativeWgslDiagnostic {
    pub(super) fn at(
        source: &str,
        filename: &str,
        offset: usize,
        kind: NativeWgslDiagnosticKind,
        message: impl Into<String>,
    ) -> Self {
        let (_, line, column) = crate::shader_module::source_position(source, offset);
        Self {
            filename: filename.into(),
            line,
            column,
            kind,
            message: message.into(),
        }
    }
}
impl fmt::Display for NativeWgslDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{}: WGSL {:?}: {}",
            self.filename, self.line, self.column, self.kind, self.message
        )
    }
}
impl std::error::Error for NativeWgslDiagnostic {}

/// 保留Naga的完整错误因果链；外层Function错误不能遮住真正的类型/控制流原因。
pub(super) use crate::shader_module::cause_chain;

pub(super) fn naga_validation(
    source: &str,
    filename: &str,
    error: &naga::WithSpan<naga::valid::ValidationError>,
) -> NativeWgslDiagnostic {
    // Naga可同时标记整函数和具体表达式；优先最窄的作者span，不能退化成函数首行。
    let offset =
        crate::shader_module::narrowest_offset(source, error.spans().map(|(span, _)| *span));
    NativeWgslDiagnostic::at(
        source,
        filename,
        offset,
        NativeWgslDiagnosticKind::Validation,
        format!("Naga语义验证失败：{}", cause_chain(error.as_inner())),
    )
}
