//! 运行包的完整配置初值：严格拒绝非法值，不提高作者资源预算。
use super::ProductionRendererConfig;

/// 后端无关的已验证配置；版本和字节布局仅由资产包 codec 维护。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RuntimeRenderOptions {
    config: ProductionRendererConfig,
}

/// 冷配置错误；实际设备支持和联合资源准入仍由 renderer 判定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeRenderOptionsError {
    pub field: &'static str,
    pub reason: &'static str,
}

impl std::fmt::Display for RuntimeRenderOptionsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "运行时渲染配置 {} 无效：{}", self.field, self.reason)
    }
}
impl std::error::Error for RuntimeRenderOptionsError {}

impl RuntimeRenderOptions {
    /// 保存完整原值，不用 sanitized 的修正结果冒充作者配置。
    pub fn new(config: ProductionRendererConfig) -> Result<Self, RuntimeRenderOptionsError> {
        let result = Self { config };
        result.validate()?;
        Ok(result)
    }

    /// 返回同一份配置的轻量副本；不重造预算、开关或画质默认值。
    pub fn renderer_config(&self) -> ProductionRendererConfig {
        self.config
    }

    /// 检查 CPU 可证明的合同，合法零预算保持零。
    pub fn validate(&self) -> Result<(), RuntimeRenderOptionsError> {
        let c = self.config;
        let fail = |field, reason| RuntimeRenderOptionsError { field, reason };
        c.spatial_maintenance_settings.validate().map_err(|_| {
            fail(
                "spatial_maintenance_settings",
                "空间维护预设必须在合法数值范围内",
            )
        })?;
        c.screen_ao_settings
            .validate()
            .map_err(|reason| fail("screen_ao_settings", reason))?;
        c.specular_aa_settings
            .validate()
            .map_err(|error| fail(error.field, error.reason))?;
        c.shadow_cascades
            .validate()
            .map_err(|error| fail(error.field, error.reason))?;
        if c.upload_staging_budget_bytes < 65_536 {
            return Err(fail(
                "upload_staging_budget_bytes",
                "上传池至少需要65536字节",
            ));
        }
        if !(1..=64).contains(&c.max_pending_upload_frames) {
            return Err(fail(
                "max_pending_upload_frames",
                "挂起上传帧必须在1..=64内",
            ));
        }
        if c.geometry_page_bytes < 4 {
            return Err(fail("geometry_page_bytes", "几何页必须至少容纳一个u32元素"));
        }
        if !(0..=32).contains(&c.shadow_depth_bias) {
            return Err(fail("shadow_depth_bias", "深度偏移必须在0..=32内"));
        }
        for (field, value, min, max) in [
            ("shadow_normal_bias", c.shadow_normal_bias, 0.0, 0.05),
            ("exposure_ev", c.exposure_ev, -12.0, 12.0),
            ("bloom.threshold", c.bloom.threshold, 0.0, 32.0),
            ("bloom.knee", c.bloom.knee, 0.001, 8.0),
            ("bloom.intensity", c.bloom.intensity, 0.0, 4.0),
        ] {
            if !value.is_finite() || !(min..=max).contains(&value) {
                return Err(fail(field, "数值必须有限且在生产允许范围内"));
            }
        }
        if !c.mesh_lod_screen_error_pixels.is_finite()
            || (c.gpu_mesh_lod
                && !(0.0 < c.mesh_lod_screen_error_pixels
                    && c.mesh_lod_screen_error_pixels <= 1.0e6))
        {
            return Err(fail(
                "mesh_lod_screen_error_pixels",
                "启用LOD时阈值必须在(0,1000000]内",
            ));
        }
        // 与帧图及设备准入一致。观察模式不能用原始网格替代实际 LOD 遮挡物。
        // 配对查询模式在种子选择时排除多层几何，由 LOD Count 消费本帧的保守深度。
        if c.gpu_mesh_lod && c.gpu_occlusion_producer && !c.gpu_occlusion_culling {
            return Err(fail(
                "gpu_occlusion_producer",
                "当前LOD与HZB观察producer不能同时启用",
            ));
        }
        c.material_texture_streaming
            .validate_for_policy(
                c.material_texture_residency,
                c.resident_texture_budget_bytes,
                c.upload_staging_budget_bytes,
            )
            .map_err(|e| fail(e.field, e.reason))?;
        c.material_texture_residency
            .validate()
            .map_err(|reason| fail("material_texture_residency", reason))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lod_accepts_paired_occlusion_but_rejects_observation_only() {
        let mut config = ProductionRendererConfig {
            gpu_visibility: true,
            gpu_mesh_lod: true,
            gpu_occlusion_producer: true,
            gpu_occlusion_culling: false,
            ..Default::default()
        };
        assert_eq!(
            RuntimeRenderOptions::new(config).unwrap_err().field,
            "gpu_occlusion_producer"
        );
        config.gpu_occlusion_culling = true;
        let options = RuntimeRenderOptions::new(config).unwrap();
        assert_eq!(options.renderer_config(), config);
    }
}
