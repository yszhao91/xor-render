//! 图事实来自实际获准计划/已提交资源，而不是能力开关或历史cached尺寸。
use super::{
    OcclusionFramePlan, OcclusionProducer,
    planning::{CatalogAction, FrameAction},
};
use crate::production::OcclusionGraphState;

impl OcclusionProducer {
    pub(in crate::canvas_wgpu::scene) fn planned_graph_state(
        &self,
        plan: &OcclusionFramePlan,
    ) -> OcclusionGraphState {
        match &plan.action {
            FrameAction::NoWork { .. } => OcclusionGraphState::Disabled,
            FrameAction::Render { catalog, views, .. } => OcclusionGraphState::Render {
                seed_nonempty: match catalog {
                    CatalogAction::Reuse => self.catalog.is_some(),
                    CatalogAction::Replace(..) => true,
                    CatalogAction::Empty => false,
                },
                view_count: views.len(),
            },
        }
    }

    pub(in crate::canvas_wgpu::scene) fn graph_state(&self) -> OcclusionGraphState {
        if self.has_render_work() {
            OcclusionGraphState::Render {
                seed_nonempty: self.has_seed_selection(),
                view_count: self.frame_views.len(),
            }
        } else {
            OcclusionGraphState::Disabled
        }
    }
}
