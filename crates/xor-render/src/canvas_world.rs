//! f64 作者位置与局部 f32 渲染域的边界；不将 Shader 或局部网格改为双精度。
mod coordinates;
mod frame;
mod localize;
mod source;
#[cfg(test)]
mod tests;

pub use frame::{CanvasWorldError, CanvasWorldFrame};
pub use source::{CanvasWorldSceneSnapshot, CanvasWorldSelectionRay};
