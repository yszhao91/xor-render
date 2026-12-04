//! 只对实际glass族校验获准设备；没有扩展的旧低限额路径不回归。
use super::super::ScenePipelines;
use crate::canvas_wgpu::CanvasRenderError;
impl ScenePipelines {
    pub(super) fn validate_glass_limits(
        &self,
        device: &wgpu::Device,
        coat: bool,
        spec: bool,
    ) -> Result<(), CanvasRenderError> {
        let l = device.limits();
        let full = self.environment_flavor != super::super::EnvironmentPipelineFlavor::LegacyModes;
        let stats = self.material_quality == crate::production::SpecularAaMode::GeometricAndTexture;
        let textures = 6
            + 1
            + u32::from(full) * 3
            + u32::from(stats) * 2
            + u32::from(coat) * (3 + u32::from(stats) * 2)
            + u32::from(spec) * 2
            + 4;
        let samplers = 5 + 1 + u32::from(full) + u32::from(coat) * 3 + u32::from(spec) * 2 + 3;
        let uniforms = 2
            + 1
            + u32::from(coat)
            + u32::from(spec)
            + 1
            + u32::from(full)
            + u32::from(self.shadow_cascades)
            + 2
            + 2 * u32::from(!self.storage_instances);
        let dynamic = 3 + u32::from(self.shadow_cascades);
        if l.max_sampled_textures_per_shader_stage < textures
            || l.max_samplers_per_shader_stage < samplers
            || l.max_uniform_buffers_per_shader_stage < uniforms
            || l.max_bindings_per_bind_group < 52
            || l.max_bind_groups < 4
            || l.max_dynamic_uniform_buffers_per_pipeline_layout < dynamic
            || l.max_uniform_buffer_binding_size < super::super::super::SCENE_PARAMS_SIZE
        {
            return Err(CanvasRenderError::InvalidSceneInstance {
                object_id: "__xor_glass_capabilities".into(),
                reason: "实际玻璃/清漆/高光/统计组合超过获准的贴图、采样器、Uniform或动态绑定限额",
            });
        }
        Ok(())
    }
}
