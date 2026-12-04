//! 阴影族使用原target账本；纯准入与实际提交隔开，不与主图resize耦合。
use super::{SceneRenderer, shadow_families::ShadowFamiliesPlan};
use crate::canvas_wgpu::{CanvasRenderError, views::FrameViewsPlan};
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_shadow_resources(
        &self,
        device: &wgpu::Device,
        views: &FrameViewsPlan,
    ) -> Result<ShadowFamiliesPlan, CanvasRenderError> {
        self.shadow_families.plan(
            &device.limits(),
            views,
            self.config.shadow_quality,
            self.config.directional_shadow_mode,
            &self.target_budget,
        )
    }
    pub(in crate::canvas_wgpu) fn commit_shadow_resources(
        &mut self,
        device: &wgpu::Device,
        plan: ShadowFamiliesPlan,
    ) {
        self.shadow_families.commit(device, plan);
    }
}
