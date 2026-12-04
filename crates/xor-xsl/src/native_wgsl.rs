//! 原生WGSL表面模块：保留控制流、执行Naga验证并按IR身份隔离符号。
//! 只证明此语义模块；实际设备、selector上下文、绑定布局和GPU发布仍须Renderer验证。
mod abi;
mod budget;
mod compiler;
mod control_flow;
mod diagnostic;
mod emission;
mod host;
mod identity;
mod input_usage;
pub(crate) mod intrinsics;
mod mask;
mod parameter_imports;
mod reflection;
mod types;
mod uniformity;
mod validation;

pub use abi::abi_source;
pub use budget::{MAX_SOURCE_BYTES, compile_working_bytes};
pub use compiler::compile;
pub use diagnostic::{NativeWgslDiagnostic, NativeWgslDiagnosticKind};
pub use host::{
    SurfaceHostBindings, SurfaceHostInterface, SurfaceHostLimits, SurfaceHostParameterBinding,
    SurfaceHostTextureBinding, host_interface, link_host, link_host_wgsl,
};
pub use identity::{artifact_abi_version, compiler_fingerprint};
pub use types::{
    NativeWgslEmission, NativeWgslExports, NativeWgslImportEmission, NativeWgslLimits,
    NativeWgslMask, NativeWgslOptions, NativeWgslParameterImportEmission, NativeWgslProgram,
    NativeWgslReflection, NativeWgslResourceBinding, NativeWgslResourceKind,
    NativeWgslResourceReflection, NativeWgslStages, NativeWgslTextureOperation,
};

/// 语义ABI版本；它不是Renderer的物理Uniform或绑定布局版本。
pub const ABI_VERSION: &str = "xor-native-surface/4";
/// 带可选作者Mask根的产物版本；无Mask仍使用ABI4，旧reader必须拒绝ABI5。
pub const MASK_ABI_VERSION: &str = "xor-native-surface/5";

#[cfg(test)]
mod tests;
