//! 显式override特化复用Naga常量求值与裁剪，绝不另建IR或程序缓存。
mod effective;
pub(super) mod emission;
pub(super) mod layout_equivalence;
mod normalize;
mod pipeline;
mod resolved;
mod stage;
mod types;
pub use pipeline::{specialize_shader_module, specialize_shader_stage};
pub use stage::SpecializedShaderStage;
pub use types::{ShaderModuleOverrideSelector, ShaderModuleOverrideValue, ShaderModuleScalarValue};
