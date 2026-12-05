//! 先区分实际设备的采样与生成能力，不能先创建非法布局再降级。
use crate::canvas_wgpu::CanvasRenderError;

/// RGBA32F仅由textureLoad读取，不需要FLOAT32_FILTERABLE或过滤标记。
pub(super) fn projection_format_supported(format: &wgpu::TextureFormatFeatures) -> bool {
    format
        .allowed_usages
        .contains(wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::canvas_wgpu) enum EnvironmentPipelineFlavor {
    FullBindings,
    LegacyModes,
}

#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu) struct EnvironmentCapabilities {
    pub sampling_supported: bool,
    pub cook_supported: bool,
    pub(super) sheen_cook_supported: bool,
    pub(super) limits: wgpu::Limits,
    pub(super) hdr_enabled: bool,
}

impl EnvironmentCapabilities {
    /// 必须传入已请求Device的限制与features，不是Adapter最大能力。
    pub(in crate::canvas_wgpu) fn new(limits: wgpu::Limits, features: wgpu::Features) -> Self {
        let format = wgpu::TextureFormat::Rgba16Float.guaranteed_format_features(features);
        let sampling_supported = limits.max_bind_groups >= 4
            && limits.max_bindings_per_bind_group >= 7
            && limits.max_sampled_textures_per_shader_stage >= 10
            && limits.max_samplers_per_shader_stage >= 3
            && limits.max_uniform_buffers_per_shader_stage >= 3
            && limits.max_uniform_buffer_binding_size >= 64
            && limits.max_buffer_size >= 64
            && limits.max_texture_array_layers >= 6
            && limits.max_texture_dimension_2d >= 1
            && format
                .allowed_usages
                .contains(wgpu::TextureUsages::TEXTURE_BINDING)
            && format
                .flags
                .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE);
        let cook_supported = sampling_supported
            && limits.max_texture_dimension_2d >= 256
            && limits.max_storage_textures_per_shader_stage >= 2
            && limits.max_dynamic_uniform_buffers_per_pipeline_layout >= 1
            && limits.max_compute_workgroup_size_x >= 8
            && limits.max_compute_workgroup_size_y >= 8
            && limits.max_compute_workgroup_size_z >= 1
            && limits.max_compute_invocations_per_workgroup >= 64
            && limits.max_compute_workgroups_per_dimension >= 1
            && format
                .allowed_usages
                .contains(wgpu::TextureUsages::STORAGE_BINDING)
            && projection_format_supported(
                &wgpu::TextureFormat::Rgba32Float.guaranteed_format_features(features),
            );
        // 独立E与Charlie只用RGBA16F，不把HDR的RGBA32F投影/256尺寸限制强套到Direct。
        let sheen_cook_supported = sampling_supported
            && limits.max_texture_dimension_2d >= 128
            && limits.max_storage_textures_per_shader_stage >= 1
            && limits.max_dynamic_uniform_buffers_per_pipeline_layout >= 1
            && limits.max_compute_workgroup_size_x >= 8
            && limits.max_compute_workgroup_size_y >= 8
            && limits.max_compute_workgroup_size_z >= 1
            && limits.max_compute_invocations_per_workgroup >= 64
            && limits.max_compute_workgroups_per_dimension >= 1
            && format
                .allowed_usages
                .contains(wgpu::TextureUsages::STORAGE_BINDING);
        Self {
            sampling_supported,
            cook_supported,
            sheen_cook_supported,
            limits,
            hdr_enabled: true,
        }
    }

    /// 配置只禁用HDR生成，不能让足够采样的设备错误退到旧布局。
    pub(in crate::canvas_wgpu) fn with_hdr_enabled(mut self, enabled: bool) -> Self {
        self.hdr_enabled = enabled;
        self
    }

    /// FS真实公共族：Storage四个Uniform；Attrs另有224B材质和512B命名bank，共六个。
    pub(in crate::canvas_wgpu) fn with_material_sampling(
        mut self,
        storage_instances: bool,
    ) -> Self {
        let uniforms = if storage_instances { 4 } else { 6 };
        self.sampling_supported &= self.limits.max_uniform_buffers_per_shader_stage >= uniforms
            && self.limits.max_samplers_per_shader_stage >= 7
            && self.limits.max_uniform_buffer_binding_size
                >= if storage_instances { 288 } else { 512 };
        self.cook_supported &= self.sampling_supported;
        self.sheen_cook_supported &= self.sampling_supported;
        self
    }

    /// 两张统计planes参与Full FS，弱采样设备仍可采用合法Legacy材质族。
    pub(in crate::canvas_wgpu) fn with_normal_statistics(mut self, enabled: bool) -> Self {
        if enabled {
            self.sampling_supported &= self.limits.max_sampled_textures_per_shader_stage >= 12;
            self.cook_supported &= self.sampling_supported;
            self.sheen_cook_supported &= self.sampling_supported;
        }
        self
    }

    pub(in crate::canvas_wgpu) fn flavor(&self) -> EnvironmentPipelineFlavor {
        if self.sampling_supported {
            EnvironmentPipelineFlavor::FullBindings
        } else {
            EnvironmentPipelineFlavor::LegacyModes
        }
    }

    /// 仅判断候选变体；不能将这些额外限制加入默认串行的require_cook。
    pub(super) fn cooperative_diffuse_supported(&self) -> bool {
        self.cook_supported
            && self.limits.max_compute_workgroup_storage_size >= 1024
            && self.limits.max_compute_workgroups_per_dimension >= 32
    }

    /// E能量表属于Direct Sheen，不随HDR配置禁用；仍要求同Device实际计算布局。
    pub(super) fn require_sheen_energy(&self) -> Result<(), CanvasRenderError> {
        if !self.sheen_cook_supported {
            return Err(CanvasRenderError::UnsupportedGpuEnvironment {
                reason: "已请求设备不满足独立Sheen能量表实际计算布局",
            });
        }
        Ok(())
    }

    pub(super) fn require_cook(&self) -> Result<(), CanvasRenderError> {
        if !self.hdr_enabled {
            return Err(CanvasRenderError::UnsupportedGpuEnvironment {
                reason: "配置已禁用HDR环境生成",
            });
        }
        if !self.cook_supported {
            return Err(CanvasRenderError::UnsupportedGpuEnvironment {
                reason: "已请求设备不满足完整环境采样或8×8计算生成布局",
            });
        }
        Ok(())
    }
}
