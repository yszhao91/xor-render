//! 质量请求与实际资源版本分别保存；失败准入不得发布接受状态。
use super::SceneRenderer;
use crate::production::{
    MaterialTextureEncodingPolicy, MaterialTextureResidencyPolicy, TextureEncodingDecision,
};

pub(super) fn validate_sampling_layout(
    device: &wgpu::Device,
    config: crate::production::ProductionRendererConfig,
) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
    let storage = super::instance_binding::storage_instances(device);
    let environment =
        super::environment::EnvironmentCapabilities::new(device.limits(), device.features())
            .with_hdr_enabled(config.gpu_environment_ibl)
            .with_material_sampling(storage)
            .with_normal_statistics(
                config.specular_aa == crate::production::SpecularAaMode::GeometricAndTexture,
            );
    super::ScenePipelines::validate_normal_moment_limits(device, &config, environment.flavor())?;
    super::terrain::surface_normals::limits::validate_device(
        device,
        &config,
        environment.flavor(),
    )?;
    validate_sampling_limits(&device.limits(), storage, environment.sampling_supported)
}

/// 按实际选定的FS布局核对；Legacy不能被Full环境可选项错误拒绝。
fn validate_sampling_limits(
    limits: &wgpu::Limits,
    storage: bool,
    full_environment: bool,
) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
    let uniforms = if storage { 3 } else { 5 } + u64::from(full_environment);
    for (limit, required, available) in [
        (
            "max_uniform_buffer_binding_size",
            if storage { 288 } else { 512 },
            limits.max_uniform_buffer_binding_size,
        ),
        (
            "max_bindings_per_bind_group",
            52,
            u64::from(limits.max_bindings_per_bind_group),
        ),
        (
            "max_samplers_per_shader_stage",
            6 + u64::from(full_environment),
            u64::from(limits.max_samplers_per_shader_stage),
        ),
        (
            "max_uniform_buffers_per_shader_stage",
            uniforms,
            u64::from(limits.max_uniform_buffers_per_shader_stage),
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

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn requested_material_texture_encoding(
        &self,
    ) -> MaterialTextureEncodingPolicy {
        self.config.material_texture_encoding
    }

    pub(in crate::canvas_wgpu) fn accepted_material_texture_encoding(
        &self,
    ) -> MaterialTextureEncodingPolicy {
        self.accepted_material_texture_encoding
    }

    /// 编码请求和mip质量共用原联合事务；此处不先发布接受状态。
    pub(in crate::canvas_wgpu) fn request_material_texture_encoding(
        &mut self,
        policy: MaterialTextureEncodingPolicy,
    ) -> bool {
        if self.config.material_texture_encoding == policy {
            return false;
        }
        self.config.material_texture_encoding = policy;
        true
    }

    pub(in crate::canvas_wgpu) fn material_texture_encoding_decisions(
        &self,
    ) -> std::sync::Arc<[TextureEncodingDecision]> {
        // 空目录只共享不可变元数据；不是GPU身份，首次准入失败也不能逐帧刷日志。
        static EMPTY: std::sync::OnceLock<std::sync::Arc<[TextureEncodingDecision]>> =
            std::sync::OnceLock::new();
        self.materials
            .as_ref()
            .map(|cache| cache.encoding_decisions().clone())
            .unwrap_or_else(|| EMPTY.get_or_init(|| std::sync::Arc::from([])).clone())
    }

    pub(in crate::canvas_wgpu) fn requested_material_texture_residency(
        &self,
    ) -> MaterialTextureResidencyPolicy {
        self.config.material_texture_residency
    }

    pub(in crate::canvas_wgpu) fn accepted_material_texture_residency(
        &self,
    ) -> MaterialTextureResidencyPolicy {
        self.accepted_material_texture_residency
    }

    /// 调用方已完成纯数值预检；此处只发布请求，不触碰GPU或接受值。
    pub(in crate::canvas_wgpu) fn request_material_texture_residency(
        &mut self,
        policy: MaterialTextureResidencyPolicy,
    ) -> bool {
        if self.config.material_texture_residency == policy {
            return false;
        }
        self.config.material_texture_residency = policy;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sampling_binding_and_actual_storage_attributes_environment_limits_are_preflighted() {
        let mut limits = wgpu::Limits {
            max_bindings_per_bind_group: 52,
            max_uniform_buffers_per_shader_stage: 5,
            ..Default::default()
        };
        assert!(validate_sampling_limits(&limits, true, true).is_ok());
        assert!(validate_sampling_limits(&limits, false, false).is_ok());
        assert!(validate_sampling_limits(&limits, false, true).is_err());
        let environment = super::super::environment::EnvironmentCapabilities::new(
            limits.clone(),
            wgpu::Features::empty(),
        );
        assert!(
            environment
                .clone()
                .with_material_sampling(true)
                .sampling_supported
        );
        assert!(!environment.with_material_sampling(false).sampling_supported);
        limits.max_uniform_buffers_per_shader_stage = 6;
        assert!(validate_sampling_limits(&limits, false, true).is_ok());
        assert!(
            super::super::environment::EnvironmentCapabilities::new(
                limits.clone(),
                wgpu::Features::empty()
            )
            .with_material_sampling(false)
            .sampling_supported
        );
        limits.max_uniform_buffer_binding_size = 511;
        assert!(validate_sampling_limits(&limits, false, false).is_err());
        assert!(
            !super::super::environment::EnvironmentCapabilities::new(
                limits.clone(),
                wgpu::Features::empty()
            )
            .with_material_sampling(false)
            .sampling_supported
        );
        limits.max_uniform_buffer_binding_size = 512;
        assert!(validate_sampling_limits(&limits, false, true).is_ok());
        limits.max_bindings_per_bind_group = 51;
        assert!(matches!(
            validate_sampling_limits(&limits, true, false),
            Err(
                crate::canvas_wgpu::CanvasRenderError::UnsupportedMaterialSampling {
                    limit: "max_bindings_per_bind_group",
                    required: 52,
                    available: 51
                }
            )
        ));
        limits.max_bindings_per_bind_group = 52;
        limits.max_samplers_per_shader_stage = 6;
        assert!(validate_sampling_limits(&limits, true, false).is_ok());
        assert!(validate_sampling_limits(&limits, true, true).is_err());
        assert!(
            !super::super::environment::EnvironmentCapabilities::new(
                limits.clone(),
                wgpu::Features::empty()
            )
            .with_material_sampling(true)
            .sampling_supported
        );
        limits.max_samplers_per_shader_stage = 5;
        assert!(validate_sampling_limits(&limits, true, false).is_err());
        limits.max_samplers_per_shader_stage = 7;
        limits.max_uniform_buffers_per_shader_stage = 3;
        assert!(validate_sampling_limits(&limits, true, false).is_ok());
        assert!(validate_sampling_limits(&limits, false, false).is_err());
    }
}
