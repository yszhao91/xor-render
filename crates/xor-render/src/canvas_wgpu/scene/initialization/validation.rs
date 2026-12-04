//! 固定场景/顶点/Uniform种子在创建PSO或业务缓存前准入。
use super::{uniform_seed, SceneRenderer};
use crate::production::ProductionRendererConfig;
impl SceneRenderer {
    /// 休眠预设同样严格验证，sanitized不修正作者值。
    pub(super) fn validate_spatial_maintenance(
        config: ProductionRendererConfig,
    ) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
        config
            .spatial_maintenance_settings
            .validate()
            .map_err(
                |error| crate::canvas_wgpu::CanvasRenderError::InvalidSpatialMaintenance {
                    reason: error.to_string(),
                },
            )
    }

    /// 纯作者预检：sanitize前后均使用同份预设，不创建任何GPU资源。
    pub(super) fn validate_specular_aa(
        config: ProductionRendererConfig,
    ) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
        config.specular_aa_settings.validate().map_err(|error| {
            crate::canvas_wgpu::CanvasRenderError::InvalidSpecularAa {
                field: error.field,
                reason: error.reason,
            }
        })
    }

    /// 原请求在sanitize前验证，Auto不得借提升硬预算掩盖非法关系。
    pub(super) fn validate_texture_streaming(
        config: ProductionRendererConfig,
    ) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
        config
            .material_texture_streaming
            .validate_for_policy(
                config.material_texture_residency,
                config.resident_texture_budget_bytes,
                config.upload_staging_budget_bytes,
            )
            .map_err(
                |e| crate::canvas_wgpu::CanvasRenderError::InvalidTextureResidency {
                    texture_key: String::new(),
                    reason: e.reason,
                },
            )
    }
    /// 顶点布局与固定seed早准入；无PSO、Buffer或业务状态创建。
    pub(in crate::canvas_wgpu) fn validate_scene_table_seed(
        device: &wgpu::Device,
        config: ProductionRendererConfig,
    ) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
        Self::validate_spatial_maintenance(config)?;
        Self::validate_specular_aa(config)?;
        Self::validate_texture_streaming(config)?;
        config
            .material_texture_residency
            .validate()
            .map_err(
                |reason| crate::canvas_wgpu::CanvasRenderError::InvalidTextureResidency {
                    texture_key: String::new(),
                    reason,
                },
            )?;
        Self::validate_scene_vertex_layout(device)?;
        super::super::texture_residency::validate_sampling_layout(device, config)?;
        super::super::instance_buffers::validate_seed_budget(
            device,
            super::super::instance_binding::storage_instances(device),
            config.gpu_visibility && super::super::visibility::supported(device),
            config.scene_table_budget_bytes,
        )?;
        uniform_seed::UniformSeed::plan(&device.limits(), config.target_budget_bytes)?;
        Ok(())
    }

    /// 旧裸设备入口也在PSO创建前检查其实际选择的顶点布局。
    pub(in crate::canvas_wgpu) fn validate_scene_vertex_layout(
        device: &wgpu::Device,
    ) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
        super::super::vertex_layout::validate(
            &device.limits(),
            super::super::instance_binding::storage_instances(device),
        )
    }
}

#[cfg(test)]
mod specular_tests;
