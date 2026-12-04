//! 仅实际Wind族增加一个VERTEX静态UB；原默认组布局不变。
use std::num::NonZeroU64;
pub(in crate::canvas_wgpu::scene) fn entry() -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 7,
        visibility: wgpu::ShaderStages::VERTEX,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: NonZeroU64::new(super::abi::WindUniform::BYTES),
        },
        count: None,
    }
}
pub(in crate::canvas_wgpu::scene) fn validate(
    l: &wgpu::Limits,
    vertex_uniforms: u32,
) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
    for (limit, required, available) in [
        (
            "max_bindings_per_bind_group",
            8,
            u64::from(l.max_bindings_per_bind_group),
        ),
        (
            "max_uniform_buffers_per_shader_stage/VS",
            u64::from(vertex_uniforms),
            u64::from(l.max_uniform_buffers_per_shader_stage),
        ),
        (
            "max_uniform_buffer_binding_size",
            64,
            l.max_uniform_buffer_binding_size,
        ),
    ] {
        if available < required {
            return Err(
                crate::canvas_wgpu::CanvasRenderError::UnsupportedMaterialSampling {
                    limit,
                    required,
                    available,
                },
            );
        }
    }
    Ok(())
}
