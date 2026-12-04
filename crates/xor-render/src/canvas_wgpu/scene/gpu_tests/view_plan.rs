//! 历史私有probe按新合同解析目标视图；不创建另一份相机或掩码状态。
use super::*;
pub(super) fn resolve(
    renderer: &WgpuCanvasRenderer,
    requests: &[RenderCanvasRequest],
    extent: [u32; 2],
) -> crate::canvas_wgpu::views::FrameViewsPlan {
    crate::canvas_wgpu::views::FrameViewsPlan::plan(
        requests,
        extent,
        &renderer.camera,
        renderer
            .scene_snapshot
            .camera
            .map_or(u32::MAX, |camera| camera.cull_mask.bits()),
    )
    .expect("历史图像probe也须满足一次视图解析合同")
}
