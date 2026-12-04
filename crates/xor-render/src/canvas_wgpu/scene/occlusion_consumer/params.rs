//! 独立96B逐view query，不挤占176/224B scan、mask或相机距离lane。
use crate::canvas_wgpu::views::FrameView;
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct QueryParams {
    pub(super) vp: [[f32; 4]; 4],
    pub(super) rect: [f32; 4],
    pub(super) extent: [u32; 4],
}
impl QueryParams {
    pub(super) fn new(view: FrameView, extent: [u32; 2], mips: u32) -> Self {
        let r = view.rect;
        Self {
            vp: super::super::view_params::columns(view.raster_camera().view_projection()),
            rect: [r.x as f32, r.y as f32, r.width as f32, r.height as f32],
            extent: [extent[0], extent[1], mips, 0],
        }
    }
}
