//! 完整双lobe资源门禁；无涂层未来消费者的旧弱设备不提高要求。
use super::super::{EnvironmentPipelineFlavor, ScenePipelines};
use crate::{canvas_wgpu::CanvasRenderError, production::SpecularAaMode};
impl ScenePipelines {
    pub(super) fn validate_coating_limits(
        &self,
        device: &wgpu::Device,
    ) -> Result<(), CanvasRenderError> {
        let limits = device.limits();
        let statistics = self.material_quality == SpecularAaMode::GeometricAndTexture;
        let full = self.environment_flavor == EnvironmentPipelineFlavor::FullBindings;
        let sampled = 10 + u64::from(full) * 3 + u64::from(statistics) * 4;
        let uniforms = 4
            + 2 * u64::from(!self.storage_instances)
            + u64::from(full)
            + u64::from(self.shadow_cascades);
        for (limit, required, available) in [
            (
                "max_bindings_per_bind_group",
                52,
                u64::from(limits.max_bindings_per_bind_group),
            ),
            (
                "max_sampled_textures_per_shader_stage",
                sampled,
                u64::from(limits.max_sampled_textures_per_shader_stage),
            ),
            (
                "max_samplers_per_shader_stage",
                9 + u64::from(full),
                u64::from(limits.max_samplers_per_shader_stage),
            ),
            (
                "max_uniform_buffers_per_shader_stage",
                uniforms,
                u64::from(limits.max_uniform_buffers_per_shader_stage),
            ),
            (
                "max_uniform_buffer_binding_size",
                if self.storage_instances { 288 } else { 512 },
                limits.max_uniform_buffer_binding_size,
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
}
