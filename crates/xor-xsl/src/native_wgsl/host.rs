//! Surface真实IR与可信Host的窄适配；不替换作者文本，不接管PBR或资源管理。
mod bindings;
mod interface;
mod linking;
mod prepare;
mod types;
use crate::shader_module::{
    ShaderModuleDiagnostic as Diagnostic, ShaderModuleDiagnosticKind as Kind,
};
pub use interface::host_interface;
pub use linking::{link_host, link_host_wgsl};
pub use types::{
    SurfaceHostBindings, SurfaceHostInterface, SurfaceHostLimits, SurfaceHostParameterBinding,
    SurfaceHostTextureBinding,
};
type Result<T> = std::result::Result<T, Diagnostic>;
fn fail(kind: Kind, message: impl Into<String>) -> Diagnostic {
    Diagnostic::at("", "Surface Host链接", 0, kind, message)
}

#[cfg(test)]
mod tests;
