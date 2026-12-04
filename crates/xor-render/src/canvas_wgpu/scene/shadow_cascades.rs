//! 获准级联数学与配对Uniform；资源准入在原shadow_families域一次完成。
mod fit;
mod planning;
mod split;
#[cfg(test)]
mod tests;
mod types;
pub(in crate::canvas_wgpu::scene) mod uniforms;

pub(in crate::canvas_wgpu) use planning::FrameShadowGeometryPlan;
pub(in crate::canvas_wgpu::scene) use types::{
    ShadowCsmParams, ShadowSliceKey, ShadowSliceSelector,
};
