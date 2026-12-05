//! 同次已裁剪raster相机；不能拿semantic或未抖动矩阵重建当前Surface。
use crate::{canvas_wgpu::views::FrameView, production::ScreenAoSettings};
use bytemuck::{Pod, Zeroable};
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct ScreenAoParams {
    inverse_view_projection: [[f32; 4]; 4],
    view_projection: [[f32; 4]; 4],
    rect: [u32; 4],
    settings: [f32; 4],
}
impl ScreenAoParams {
    pub(super) fn new(view: &FrameView, settings: ScreenAoSettings) -> Self {
        let camera = view.raster_camera();
        let matrix = |m: rcmg_core::Mat4| {
            [
                m.x_axis.to_array(),
                m.y_axis.to_array(),
                m.z_axis.to_array(),
                m.w_axis.to_array(),
            ]
        };
        Self {
            inverse_view_projection: matrix(camera.inverse_view_projection()),
            view_projection: matrix(camera.view_projection()),
            rect: [view.rect.x, view.rect.y, view.rect.width, view.rect.height],
            settings: [settings.radius, settings.intensity, settings.bias, 0.0],
        }
    }
}
