//! 直接及独立caster间接Shadow PSO；材质/深度/绕序合同完全共用。
use super::{render_pipeline, shadow_depth_state, vertex_buffers};

#[allow(clippy::too_many_arguments)]
pub(in crate::canvas_wgpu::scene) fn shadow_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    shadow_depth_bias: i32,
    label: &str,
    primitive: wgpu::PrimitiveState,
    masked: bool,
    visible: bool,
    cascades: bool,
    packed: bool,
) -> wgpu::RenderPipeline {
    let mut buffers = vertex_buffers(device);
    if packed {
        debug_assert!(!masked && buffers.len() == 1);
        buffers[0] = super::vertex_layout::position_layout();
    }
    render_pipeline(
        device,
        label,
        shader,
        layout,
        if packed {
            if visible {
                "vs_packed_shadow_visible"
            } else {
                "vs_packed_shadow"
            }
        } else {
            match (masked, visible) {
                (false, false) => "vs_shadow",
                (true, false) => "vs_shadow_mask",
                (false, true) => "vs_shadow_visible",
                (true, true) => "vs_shadow_mask_visible",
            }
        },
        masked.then_some("fs_shadow_mask"),
        &buffers,
        None,
        Some(shadow_depth_state(cascades, shadow_depth_bias)),
        primitive,
        None,
        None,
        1,
    )
}
