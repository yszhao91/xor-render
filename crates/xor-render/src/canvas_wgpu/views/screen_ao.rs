//! 效果需求在16view/裁剪/身份验证前固定；不改作者公开AOV请求。
use super::FrameViewsPlan;
use crate::{
    canvas::{RenderCanvasProfile, RenderCanvasRequest},
    canvas_wgpu::{camera::OrbitCamera, CanvasRenderError},
    production::{ProductionRendererConfig, ScreenAoMode},
};
impl FrameViewsPlan {
    /// Main、Detached与Runtime沿原同次解析入口；原未启用效果保持兼容语义。
    pub(in crate::canvas_wgpu) fn plan_for_effects(
        requests: &[RenderCanvasRequest],
        host_extent: [u32; 2],
        camera: &OrbitCamera,
        mask: u32,
        config: ProductionRendererConfig,
        ordinal: u64,
    ) -> Result<Self, CanvasRenderError> {
        config
            .screen_ao_settings
            .validate()
            .map_err(|reason| super::invalid("", reason))?;
        let enabled = config.screen_ao == ScreenAoMode::Ssao;
        let mut plan = Self::plan_for_effects_inner(
            requests,
            host_extent,
            camera,
            mask,
            if config.debug_view == crate::production::DebugViewMode::Lit {
                config.temporal_aa
            } else {
                // 数据值不混入旧帧、不抖动；作者设置仍保存，切回Lit恢复原策略。
                crate::production::TemporalAaMode::Disabled
            },
            ordinal,
            enabled,
        )?;
        if enabled {
            for view in &mut plan.views {
                if view.profile != RenderCanvasProfile::Cad {
                    view.auxiliary_outputs.depth = true;
                    view.auxiliary_outputs.normal_roughness = true;
                }
            }
        }
        Ok(plan)
    }
}
