//! 有序已验证IR的唯一冷链接核；来源/handle仅在本调用栈内借用，不建立IR银行。
mod admission;
mod assembly;
mod extraction;
mod names;
mod source;
mod types;
use super::{ShaderModuleDiagnostic as Diagnostic, ShaderModuleDiagnosticKind as Kind};
pub(crate) use admission::qualify;
pub(crate) use assembly::{link, link_with_sources};
pub(crate) use extraction::extract;
pub(crate) use source::SourceMap;
pub(crate) use types::{AdditionalSource, FunctionBind, FunctionRef, LinkRequest, Side, TypeBind};
type Result<T> = std::result::Result<T, Diagnostic>;
fn fail(kind: Kind, message: impl Into<String>) -> Diagnostic {
    Diagnostic::at("", "Shader IR链接", 0, kind, message)
}
