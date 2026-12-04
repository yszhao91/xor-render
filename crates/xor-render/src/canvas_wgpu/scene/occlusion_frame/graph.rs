//! 给整帧联合纯图计划提供未来M1事实；本域不再用Fallback代替实际ENV验证。
use super::{super::SceneRenderer, SceneOcclusionPlan};
use crate::production::OcclusionGraphState;

impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn planned_occlusion_graph_state(
        &self,
        plan: &SceneOcclusionPlan,
    ) -> OcclusionGraphState {
        let state = self.occlusion.planned_graph_state(&plan.producer);
        debug_assert_eq!(
            plan.producer.has_render_work(),
            state != OcclusionGraphState::Disabled
        );
        state
    }

    pub(in crate::canvas_wgpu::scene) fn occlusion_graph_state(&self) -> OcclusionGraphState {
        self.occlusion.graph_state()
    }
}
