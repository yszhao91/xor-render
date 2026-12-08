//! 实际Adapter/Device闭合设备域的质量准入，不用跨Instance局部ID判断来源。
use super::{CanvasRenderError, WgpuCanvasRenderer};
use crate::production::{ProductionRendererConfig, SceneMsaaMode};
use std::sync::Arc;
use xor_gpu::GpuContext;

impl WgpuCanvasRenderer {
    /// 原设备身份及帧附件完全匹配才可跨文档移交；设备恢复后的旧对象不能复用。
    pub fn matches_frame_target(
        &self,
        context: &Arc<GpuContext>,
        format: wgpu::TextureFormat,
        sample_count: u32,
    ) -> bool {
        self.gpu_context
            .as_ref()
            .is_some_and(|owner| Arc::ptr_eq(owner, context))
            && self.format == format
            && self.sample_count == sample_count
    }

    /// 交出文档所有权时隔断时域历史与原view手势；不是新的成功编码/提交。
    pub fn retire_document_view(&mut self, view_id: &str) {
        self.remove_view_interaction(view_id);
        // 文件移交退休全部旧view；不能只清理最后绘制的那一个入口。
        self.view_interactions = Default::default();
        self.scene.invalidate_untracked_history();
        self.temporal_sample_ordinal = 0;
        self.camera = Default::default();
        self.camera_rebind_required = true;
    }
    /// 从真实共享设备工厂创建渲染器；输出、MSAA和固定seed在资源创建前准入。
    pub fn try_with_context(
        context: &Arc<GpuContext>,
        format: wgpu::TextureFormat,
        output_sample_count: u32,
        config: ProductionRendererConfig,
    ) -> Result<Self, CanvasRenderError> {
        Self::with_context_profile(context, format, output_sample_count, config, None)
    }
    /// 复用工厂原primitive与CPU额度，不提前构造完整Renderer。
    pub fn try_with_context_and_cpu_profile(
        context: &Arc<GpuContext>,
        format: wgpu::TextureFormat,
        output_sample_count: u32,
        config: ProductionRendererConfig,
        profile: &super::SceneCpuProfile,
    ) -> Result<Self, CanvasRenderError> {
        if !profile.matches_context(context, config, profile.gizmo(), profile.world_frame()) {
            return Err(CanvasRenderError::SceneCpuPreparationInvalid {
                reason: "CPU工厂设备或质量配置已变",
            });
        }
        Self::with_context_profile(context, format, output_sample_count, config, Some(profile))
    }
    fn with_context_profile(
        context: &Arc<GpuContext>,
        format: wgpu::TextureFormat,
        output_sample_count: u32,
        config: ProductionRendererConfig,
        profile: Option<&super::SceneCpuProfile>,
    ) -> Result<Self, CanvasRenderError> {
        super::async_support::wait_native(Self::with_context_profile_async(
            context,
            format,
            output_sample_count,
            config,
            profile,
        ))
    }

    /// 异步校验全部初始资源后才交付渲染器；浏览器与原生共用同一创建路径。
    pub async fn try_with_context_async(
        context: &Arc<GpuContext>,
        format: wgpu::TextureFormat,
        output_sample_count: u32,
        config: ProductionRendererConfig,
    ) -> Result<Self, CanvasRenderError> {
        Self::with_context_profile_async(context, format, output_sample_count, config, None).await
    }

    async fn with_context_profile_async(
        context: &Arc<GpuContext>,
        format: wgpu::TextureFormat,
        output_sample_count: u32,
        config: ProductionRendererConfig,
        profile: Option<&super::SceneCpuProfile>,
    ) -> Result<Self, CanvasRenderError> {
        context
            .ensure_available()
            .map_err(CanvasRenderError::GpuDeviceLost)?;
        super::SceneRenderer::validate_scene_table_seed(context.device(), config)?;
        let output = context.format_features(format);
        if format.is_depth_stencil_format()
            || !output
                .allowed_usages
                .contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
            || !output.flags.sample_count_supported(output_sample_count)
        {
            return Err(CanvasRenderError::UnsupportedCanvasOutput {
                reason: "需要获准的颜色附件格式与实际采样数",
            });
        }
        if config.gpu_visibility && super::scene::visibility::supported(context.device()) {
            super::scene::visibility::validate_seed_budget(
                context.device(),
                config.visibility_budget_bytes,
            )?;
        }
        if config.scene_msaa.sample_count() > 1 {
            validate_sample_shading(config.scene_msaa, context.downlevel_capabilities().flags)?;
            validate_msaa_formats(
                context.format_features(wgpu::TextureFormat::Rgba16Float),
                context.format_features(wgpu::TextureFormat::Depth32Float),
            )?;
        }
        let mut renderer = Self::from_device_async(
            context.device(),
            format,
            output_sample_count,
            config,
            context.supports_multi_draw_indexed_indirect(),
            profile,
            Some(context.as_ref()),
        )
        .await?;
        context
            .ensure_available()
            .map_err(CanvasRenderError::GpuDeviceLost)?;
        renderer.scene.authorize_draw_count(context);
        renderer.gpu_context = Some(Arc::clone(context));
        Ok(renderer)
    }
}

fn validate_sample_shading(
    mode: SceneMsaaMode,
    flags: wgpu::DownlevelFlags,
) -> Result<(), CanvasRenderError> {
    if mode.uses_sample_shading() && !flags.contains(wgpu::DownlevelFlags::MULTISAMPLED_SHADING) {
        return Err(CanvasRenderError::UnsupportedSceneMsaa {
            reason: "4×逐样本 PBR 需要适配器支持 MULTISAMPLED_SHADING",
        });
    }
    Ok(())
}

fn validate_msaa_formats(
    hdr: wgpu::TextureFormatFeatures,
    depth: wgpu::TextureFormatFeatures,
) -> Result<(), CanvasRenderError> {
    use wgpu::{TextureFormatFeatureFlags as F, TextureUsages as U};
    if !hdr
        .allowed_usages
        .contains(U::RENDER_ATTACHMENT | U::TEXTURE_BINDING)
        || !hdr
            .flags
            .contains(F::FILTERABLE | F::BLENDABLE | F::MULTISAMPLE_X4 | F::MULTISAMPLE_RESOLVE)
    {
        return Err(CanvasRenderError::UnsupportedSceneMsaa {
            reason: "Rgba16Float缺少获准的渲染/采样/混色/4×颜色resolve能力",
        });
    }
    if !depth.allowed_usages.contains(U::RENDER_ATTACHMENT)
        || !depth.flags.contains(F::MULTISAMPLE_X4)
    {
        return Err(CanvasRenderError::UnsupportedSceneMsaa {
            reason: "Depth32Float缺少获准的4×深度附件能力",
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sample_rate_is_only_required_by_sampled_pbr() {
        use wgpu::DownlevelFlags as F;
        let sampled = SceneMsaaMode::Msaa4xSampledPbr;
        assert!(validate_sample_shading(SceneMsaaMode::Msaa4x, F::empty()).is_ok());
        assert!(validate_sample_shading(sampled, F::empty()).is_err());
        assert!(validate_sample_shading(sampled, F::MULTISAMPLED_SHADING).is_ok());
        assert!(validate_sample_shading(SceneMsaaMode::Msaa4xSampleShading, F::empty()).is_err());
        assert!(
            validate_sample_shading(SceneMsaaMode::Msaa4xSampleShading, F::MULTISAMPLED_SHADING)
                .is_ok()
        );
    }
    #[test]
    fn msaa_rejects_each_missing_authorized_feature_without_requiring_depth_resolve() {
        use wgpu::{TextureFormatFeatureFlags as F, TextureUsages as U};
        let hdr = wgpu::TextureFormatFeatures {
            allowed_usages: U::RENDER_ATTACHMENT | U::TEXTURE_BINDING,
            flags: F::FILTERABLE | F::BLENDABLE | F::MULTISAMPLE_X4 | F::MULTISAMPLE_RESOLVE,
        };
        let depth = wgpu::TextureFormatFeatures {
            allowed_usages: U::RENDER_ATTACHMENT,
            flags: F::MULTISAMPLE_X4,
        };
        assert!(validate_msaa_formats(hdr, depth).is_ok());
        for flag in [
            F::FILTERABLE,
            F::BLENDABLE,
            F::MULTISAMPLE_X4,
            F::MULTISAMPLE_RESOLVE,
        ] {
            assert!(
                validate_msaa_formats(
                    wgpu::TextureFormatFeatures {
                        flags: hdr.flags - flag,
                        ..hdr
                    },
                    depth
                )
                .is_err()
            );
        }
        assert!(
            validate_msaa_formats(
                hdr,
                wgpu::TextureFormatFeatures {
                    flags: F::empty(),
                    ..depth
                }
            )
            .is_err()
        );
        assert!(
            validate_msaa_formats(
                wgpu::TextureFormatFeatures {
                    allowed_usages: U::TEXTURE_BINDING,
                    ..hdr
                },
                depth
            )
            .is_err()
        );
    }
}
