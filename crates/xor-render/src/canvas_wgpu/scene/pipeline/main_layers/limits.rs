//! 全组合真实stage门禁；不通过删除统计/环境/三图来伪造弱设备支持。
use super::super::{EnvironmentPipelineFlavor, ScenePipelines};
use crate::{canvas_wgpu::CanvasRenderError, production::SpecularAaMode};
impl ScenePipelines {
    pub(in crate::canvas_wgpu::scene) fn validate_main_layer_limits(
        &self,
        l: &wgpu::Limits,
        k: usize,
    ) -> Result<(), CanvasRenderError> {
        self.validate_main_layer_limits_for(l, k, k, false)
    }
    pub(in crate::canvas_wgpu::scene) fn validate_controlled_main_layer_limits(
        &self,
        l: &wgpu::Limits,
        k: usize,
    ) -> Result<(), CanvasRenderError> {
        self.validate_main_layer_limits_for(l, k, k, true)
    }
    /// 作者采样可借完整group1而保留opaque/visible渲染族，不能把资源等同于屏幕玻璃。
    pub(in crate::canvas_wgpu::scene) fn validate_author_main_layer_limits(
        &self,
        l: &wgpu::Limits,
        render_key: usize,
        resource_key: usize,
    ) -> Result<(), CanvasRenderError> {
        self.validate_main_layer_limits_for(l, render_key, resource_key, false)
    }
    fn validate_main_layer_limits_for(
        &self,
        l: &wgpu::Limits,
        k: usize,
        resource_key: usize,
        control: bool,
    ) -> Result<(), CanvasRenderError> {
        if k & 256 != 0 {
            super::super::super::wind::layout::validate(
                l,
                2 + 2 * u32::from(self.shadow_cascades)
                    + u32::from(self.visible.is_some() && k & 4 == 0),
            )?;
        }
        let coat = resource_key & 1 != 0;
        let spec = resource_key & 2 != 0;
        let glass = k & 4 != 0;
        let glass_resource = resource_key & 4 != 0;
        let layer = resource_key & 8 != 0;
        let ao = k & 16 != 0;
        let local = k & 32 != 0;
        let probes = k & 64 != 0;
        let lightmap = resource_key & 128 != 0;
        let full = self.environment_flavor == EnvironmentPipelineFlavor::FullBindings;
        if probes && !full {
            return Err(CanvasRenderError::UnsupportedGpuEnvironment {
                reason: "局部HDR Probe需要FullBindings",
            });
        }
        if lightmap && !full {
            return Err(CanvasRenderError::UnsupportedMaterialSampling {
                limit: "Full Lightmap sampler/layout",
                required: 1,
                available: 0,
            });
        }
        let stats = self.material_quality == SpecularAaMode::GeometricAndTexture;
        let c = u64::from(coat);
        let s = u64::from(spec);
        let g = u64::from(glass);
        let gr = u64::from(glass_resource);
        let f = u64::from(full);
        let a = u64::from(layer);
        let textures = 7
            + u64::from(control)
            + 3 * f
            + 2 * u64::from(stats)
            + c * (3 + 2 * u64::from(stats))
            + 2 * s
            + 2 * gr
            + 2 * g
            + 3 * a
            + 2 * a * f
            + u64::from(ao)
            + u64::from(k & 120 == 16 && super::super::super::cloud_volume::solar_supported(l))
            + 3 * u64::from(k & 120 == 16 && super::super::super::surface_memo::supported(l))
            + u64::from(local)
            + 2 * u64::from(probes)
            + u64::from(lightmap);
        let samplers = 6 + f + 3 * c + 2 * s + 2 * gr + g + 3 * a;
        let uniforms = 3
            + 2 * u64::from(!self.storage_instances)
            + f
            + u64::from(self.shadow_cascades)
            + c
            + s
            + gr
            + 2 * g
            + a
            + u64::from(local);
        for (limit, required, available) in [
            (
                "max_sampled_textures_per_shader_stage",
                textures,
                u64::from(l.max_sampled_textures_per_shader_stage),
            ),
            (
                "max_samplers_per_shader_stage",
                samplers,
                u64::from(l.max_samplers_per_shader_stage),
            ),
            (
                "max_uniform_buffers_per_shader_stage",
                uniforms,
                u64::from(l.max_uniform_buffers_per_shader_stage),
            ),
            (
                "max_bindings_per_bind_group",
                52 + u64::from(control),
                u64::from(l.max_bindings_per_bind_group),
            ),
            (
                "max_bind_groups",
                if glass || self.visible.is_some() {
                    4
                } else {
                    3
                },
                u64::from(l.max_bind_groups),
            ),
            (
                "max_dynamic_uniform_buffers_per_pipeline_layout",
                1 + u64::from(self.shadow_cascades) + 2 * g + u64::from(local),
                u64::from(l.max_dynamic_uniform_buffers_per_pipeline_layout),
            ),
            (
                "max_uniform_buffer_binding_size",
                if local {
                    3344
                } else {
                    super::super::super::SCENE_PARAMS_SIZE
                },
                l.max_uniform_buffer_binding_size,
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
