//! 一批view仅解析一次；实际矩阵、裁剪、输入和资源计划借同版结果。
mod camera;
pub(in crate::canvas_wgpu) mod clip_bounds;
mod frustum;
mod geometry;
mod interaction;
mod particles;
mod scene_post;
mod screen_ao;
pub(super) use frustum::FrustumSlice;
#[cfg(test)]
mod auxiliary_tests;
#[cfg(test)]
mod distance_tests;
#[cfg(test)]
mod input;
mod planning;
#[cfg(test)]
mod reverse_tests;
mod temporal;
#[cfg(test)]
mod temporal_tests;
#[cfg(test)]
mod tests;

pub(super) use camera::ViewCamera;
pub(super) use planning::{FrameView, FrameViewsPlan};

pub(super) fn invalid(id: &str, reason: &'static str) -> super::CanvasRenderError {
    super::CanvasRenderError::InvalidCanvasView {
        view_id: id.to_owned(),
        reason,
    }
}
