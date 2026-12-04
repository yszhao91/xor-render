//! 命名参数的覆盖与绑定唯一语义Owner；不拥有项目、材质父链、IO或GPU资源。
mod error;
mod operations;
mod overrides;
mod resolve;
mod storage;

pub use error::MaterialParameterBindingError;
pub use operations::MaterialParameterOverride;
pub use overrides::MaterialParameterOverrides;
pub use storage::MaterialParameterBindings;

/// 发布wire在解析覆盖JSON前的独立字节门；条目/名称/值仍执行更细的同源约束。
pub const MAX_SERIALIZED_MATERIAL_PARAMETER_OVERRIDES_BYTES: usize = 16 * 1024;

#[cfg(test)]
mod tests;
