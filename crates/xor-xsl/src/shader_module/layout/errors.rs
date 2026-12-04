//! 源输入非法、临时工作额度和锁定后端能力不足分别报告，不能混称成作者Validation。
use super::super::{ShaderModuleDiagnostic, ShaderModuleDiagnosticKind as Kind};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum LayoutError {
    Invalid(String),
    Unsupported(String),
    Budget(String),
}
impl From<&str> for LayoutError {
    fn from(value: &str) -> Self {
        Self::Unsupported(value.into())
    }
}
impl LayoutError {
    pub(crate) fn diagnostic(self, source: &str, filename: &str) -> ShaderModuleDiagnostic {
        let (kind, message) = match self {
            Self::Invalid(message) => (Kind::Validation, message),
            Self::Unsupported(message) => (Kind::Unsupported, message),
            Self::Budget(message) => (Kind::Budget, message),
        };
        ShaderModuleDiagnostic::at(source, filename, 0, kind, message)
    }
}
