//! 必须在所有PSO/种子创建前验证实际CSM布局，不提升设备额度。
use super::{EnvironmentPipelineFlavor, ScenePipelines};
use crate::{canvas_wgpu::CanvasRenderError, production::ProductionRendererConfig};

impl ScenePipelines {
    pub(in crate::canvas_wgpu) fn validate_shadow_cascade_limits(
        device: &wgpu::Device,
        config: &ProductionRendererConfig,
        flavor: EnvironmentPipelineFlavor,
    ) -> Result<(), CanvasRenderError> {
        config.shadow_cascades.validate().map_err(|error| {
            CanvasRenderError::InvalidShadowCascades {
                field: error.field,
                reason: error.reason,
            }
        })?;
        if !config.uses_shadow_cascades() {
            return Ok(());
        }
        let limits = device.limits();
        let storage = super::super::instance_binding::storage_instances(device);
        let indirect = config.gpu_visibility && super::super::visibility::supported(device);
        let full = flavor == EnvironmentPipelineFlavor::FullBindings;
        for (limit, required, available) in [
            (
                "max_bindings_per_bind_group",
                9,
                u64::from(limits.max_bindings_per_bind_group),
            ),
            (
                "max_dynamic_uniform_buffers_per_pipeline_layout",
                if indirect { 4 } else { 3 },
                u64::from(limits.max_dynamic_uniform_buffers_per_pipeline_layout),
            ),
            (
                "max_uniform_buffers_per_shader_stage/VS",
                if indirect { 4 } else { 3 },
                u64::from(limits.max_uniform_buffers_per_shader_stage),
            ),
            (
                "max_uniform_buffers_per_shader_stage/FS",
                3 + 2 * u64::from(!storage) + u64::from(full),
                u64::from(limits.max_uniform_buffers_per_shader_stage),
            ),
            (
                "max_uniform_buffer_binding_size",
                400,
                limits.max_uniform_buffer_binding_size,
            ),
            (
                "max_texture_array_layers",
                u64::from(config.shadow_cascade_count()),
                u64::from(limits.max_texture_array_layers),
            ),
        ] {
            if available < required {
                return Err(CanvasRenderError::UnsupportedShadowCascades {
                    limit,
                    required,
                    available,
                });
            }
        }
        let alignment = limits.min_uniform_buffer_offset_alignment;
        if alignment == 0 || !alignment.is_power_of_two() {
            return Err(CanvasRenderError::InvalidShadowCascades {
                field: "min_uniform_buffer_offset_alignment",
                reason: "动态Uniform对齐必须为非零二次幂",
            });
        }
        Ok(())
    }
}
