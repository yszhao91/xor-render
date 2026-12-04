//! 建筑日照的纯方向解析；作者时间属于宿主，不在Renderer增加时钟或光源系统。
mod calculation;
mod calendar;
mod lunar;
pub use lunar::{evaluate_lunar_direction, CanvasLunarPosition};
mod types;
pub use calculation::evaluate_solar_direction;
pub use types::{CanvasSolarParameters, CanvasSolarPosition};
#[cfg(test)]
mod lunar_tests;
#[cfg(test)]
mod tests;
