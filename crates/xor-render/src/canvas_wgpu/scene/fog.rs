//! 原场景雾的只读参数、唯一Shader解析核与最终着色装配。
pub(super) mod source;
mod uniform;
pub(super) use uniform::FogUniform;
#[cfg(test)]
mod math_tests;
#[cfg(test)]
mod tests;
