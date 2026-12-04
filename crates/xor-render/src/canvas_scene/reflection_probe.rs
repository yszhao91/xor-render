//! 指定HDR源的两个局部反射探针；这里只声明作者输入，不执行捕获或GPU更新。
mod error;
mod rotation;
#[cfg(test)]
mod tests;
mod types;
mod validation;

pub use error::CanvasReflectionProbeError;
pub use types::{CanvasReflectionProbeVolume, CanvasSceneReflectionProbe};
pub use validation::validate_reflection_probe_directory;

/// 第一层固定两源，不隐式截断更多作者探针。
pub const MAX_CANVAS_REFLECTION_PROBES: usize = 2;
