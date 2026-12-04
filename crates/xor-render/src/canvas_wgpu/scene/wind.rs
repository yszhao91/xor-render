//! 固定解析风：同原scene/batch、全live账本和真正submitted历史。
pub(in crate::canvas_wgpu::scene) mod abi;
pub(in crate::canvas_wgpu::scene) mod bounds;
mod demand;
pub(in crate::canvas_wgpu::scene) mod draw_bounds;
mod drawing;
mod graph;
mod integration;
pub(in crate::canvas_wgpu::scene) mod layout;
pub(in crate::canvas_wgpu::scene) mod ownership;
pub(in crate::canvas_wgpu::scene) mod programs;
pub(in crate::canvas_wgpu::scene) mod recipe;
pub(in crate::canvas_wgpu::scene) mod shader;
pub(in crate::canvas_wgpu::scene) mod state;
#[cfg(test)]
mod tests;
pub(in crate::canvas_wgpu) fn invalid(
    reason: &'static str,
) -> crate::canvas_wgpu::CanvasRenderError {
    crate::canvas_wgpu::CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_wind".into(),
        reason,
    }
}
