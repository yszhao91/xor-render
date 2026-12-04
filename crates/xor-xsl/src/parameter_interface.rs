//! 命名材质参数的唯一纯接口Owner；不持有XMT实例、GPU资源、时钟或程序缓存。
mod bounded_entries;
mod declaration;
mod directory;
mod error;
mod identity;
mod name;
mod value;

pub(crate) use bounded_entries::deserialize_bounded_entries;
pub use declaration::MaterialParameterDeclaration;
pub use directory::MaterialParameterInterface;
pub use error::MaterialParameterInterfaceError;
pub(crate) use name::deserialize as deserialize_material_parameter_name;
pub use name::validate_material_parameter_name;
pub use value::{MaterialParameterType, MaterialParameterValue};

/// 一个程序接口最多32项；每声明固定占一个16-byte逻辑cell。
pub const MAX_MATERIAL_PARAMETERS: usize = 32;
/// 名称身份按原UTF-8字节保真；不做大小写或Unicode归一化。
pub const MAX_MATERIAL_PARAMETER_NAME_BYTES: usize = 64;
/// 逻辑cell固定四个u32；它不是物理GPU绑定或缓存配额。
pub const MATERIAL_PARAMETER_CELL_BYTES: usize = 16;

#[cfg(test)]
mod tests;
