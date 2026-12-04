//! 真实基础布局多一个texture/Uniform；不足时先返回Err，不创建非法BGL。
use crate::canvas_wgpu::{CanvasRenderError, scene::environment::EnvironmentPipelineFlavor};
pub(in crate::canvas_wgpu::scene) fn validate(
    limits: &wgpu::Limits,
    storage: bool,
    full: bool,
    cascades: bool,
    statistics: bool,
) -> Result<(), CanvasRenderError> {
    let textures = 7 + 3 * u64::from(full) + 2 * u64::from(statistics);
    let uniforms = 3 + 2 * u64::from(!storage) + u64::from(full) + u64::from(cascades);
    // wgpu-core 29验证binding index<max_bindings_per_bind_group，而非仅检查条目数量。
    for (limit, required, available) in [
        (
            "max_uniform_buffer_binding_size",
            super::SURFACE_UNIFORM_BYTES,
            limits.max_uniform_buffer_binding_size,
        ),
        (
            "max_buffer_size",
            super::SURFACE_UNIFORM_BYTES,
            limits.max_buffer_size,
        ),
        (
            "max_bindings_per_bind_group",
            52,
            u64::from(limits.max_bindings_per_bind_group),
        ),
        (
            "max_sampled_textures_per_shader_stage",
            textures,
            u64::from(limits.max_sampled_textures_per_shader_stage),
        ),
        (
            "max_uniform_buffers_per_shader_stage",
            uniforms,
            u64::from(limits.max_uniform_buffers_per_shader_stage),
        ),
    ] {
        if available < required {
            return Err(CanvasRenderError::UnsupportedMaterialSampling {
                limit,
                required,
                available,
            });
        }
    }
    Ok(())
}
pub(in crate::canvas_wgpu::scene) fn validate_device(
    device: &wgpu::Device,
    config: &crate::production::ProductionRendererConfig,
    flavor: EnvironmentPipelineFlavor,
) -> Result<(), CanvasRenderError> {
    validate(
        &device.limits(),
        crate::canvas_wgpu::scene::instance_binding::storage_instances(device),
        flavor == EnvironmentPipelineFlavor::FullBindings,
        config.uses_shadow_cascades(),
        config.specular_aa == crate::production::SpecularAaMode::GeometricAndTexture,
    )
}
