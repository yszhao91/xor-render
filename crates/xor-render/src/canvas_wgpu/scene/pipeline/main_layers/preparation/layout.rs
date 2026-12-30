//! 主表面家族统一绑定布局。
use super::super::super::{bindings::layout, ScenePipelines};
pub(in crate::canvas_wgpu::scene::pipeline) fn pipeline_layout(
    device: &wgpu::Device,
    p: &ScenePipelines,
    k: usize,
    material: &wgpu::BindGroupLayout,
    lighting: &wgpu::BindGroupLayout,
    draw: Option<&wgpu::BindGroupLayout>,
) -> wgpu::PipelineLayout {
    let background =
        (k & 4 != 0).then(|| super::super::super::glass::bindings::background_layout(device));
    let fourth = background.as_ref().or(draw);
    let wind_layout = (k & 256 != 0)
        .then(|| super::super::super::bindings::uniform_layout_with_wind(device, true));
    let mut groups = vec![
        wind_layout.as_ref().unwrap_or(&p.uniform_layout),
        material,
        lighting,
    ];
    groups.extend(fourth);
    layout(device, "Xor joint surface-layers main layout", &groups)
}
