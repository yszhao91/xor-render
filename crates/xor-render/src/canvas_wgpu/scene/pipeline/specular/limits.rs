//! 依实际可选族核全部stage资源，低设备不删除统计或环境来改变作者语义。
use super::super::{EnvironmentPipelineFlavor, ScenePipelines};
use crate::{canvas_wgpu::CanvasRenderError, production::SpecularAaMode};
impl ScenePipelines {
    pub(super) fn validate_specular_limits(
        &self,
        device: &wgpu::Device,
        coated: bool,
    ) -> Result<(), CanvasRenderError> {
        let limits = device.limits();
        let stats = self.material_quality == SpecularAaMode::GeometricAndTexture;
        let full = self.environment_flavor == EnvironmentPipelineFlavor::FullBindings;
        let sampled = 9
            + 3 * u64::from(coated)
            + 2 * u64::from(stats)
            + 2 * u64::from(stats && coated)
            + 3 * u64::from(full);
        let uniforms = 4
            + 2 * u64::from(!self.storage_instances)
            + u64::from(full)
            + u64::from(self.shadow_cascades)
            + u64::from(coated);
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
                8 + 3 * u64::from(coated) + u64::from(full),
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
