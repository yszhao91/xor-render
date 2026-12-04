//! 通用WGSL模块的唯一解析/验证核；Surface政策与GPU资源/提交仍由原适配Owner拥有。
mod compile;
mod constant_value;
pub(crate) mod control_flow;
mod diagnostic;
mod identity;
pub(crate) mod ir;
pub(crate) mod layout;
mod library;
mod limits;
pub(crate) mod link;
pub(crate) mod naga_core;
mod reflection;
mod specialization;
mod target;
mod type_projection;
mod types;
pub(crate) mod uniformity;

pub use compile::compile_shader_module;
pub(crate) use constant_value::creation_array_length;
pub use diagnostic::{ShaderModuleDiagnostic, ShaderModuleDiagnosticKind};
pub(crate) use diagnostic::{cause_chain, narrowest_offset, parse_error_offset, source_position};
pub use identity::compiler_fingerprint;
pub use library::{
    CompiledShaderLibrary, ShaderLibraryBindings, ShaderLibraryEntryStage, ShaderLibraryExport,
    ShaderLibraryImport, ShaderLibraryValueType, compile_shader_library,
    link_shader_libraries_compute_entry, link_shader_libraries_entry, link_shader_library,
    link_shader_library_compute_entry,
};
pub use limits::ShaderModuleLimits;
pub(crate) use specialization::layout_equivalence::check_with as check_export_layout;
pub use specialization::*;
pub use target::{NAGA_VERSION, ShaderModuleTarget, ShaderModuleTargetError};
pub use types::*;

#[cfg(test)]
mod tests;
