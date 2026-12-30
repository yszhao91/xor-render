//! 两个入口共享基础模块时的专用栅格槽。
use super::{primitive, SurfacePipelines};
impl SurfacePipelines {
    /// 与标准不透明基本槽共用反向深度、HDR、单采样及手性，仅选择合并模块内的直射入口。
    pub(in crate::canvas_wgpu::scene::pipeline) fn joined_sun(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        mask: u8,
    ) -> Self {
        use super::super::super::passes::{camera_depth_state, render_pipeline, surface_buffers};
        use crate::canvas_wgpu::scene::targets::HDR_FORMAT;
        Self {
            primary: std::array::from_fn(|i| {
                (mask & (1 << i) != 0).then(|| {
                    render_pipeline(
                        device,
                        "Xor PBR raster variant",
                        shader,
                        layout,
                        "vs_sun",
                        Some("fs_sun"),
                        &surface_buffers(device, true),
                        Some(HDR_FORMAT),
                        Some(camera_depth_state(true)),
                        primitive(i & 2 != 0, i & 1 != 0),
                        None,
                        None,
                        1,
                    )
                })
            }),
            disabled: None,
        }
    }
}
