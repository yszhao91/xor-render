//! 四路线借同版未来根；Clean/Fullgetter为O1，Delta不再遍历改动。
use super::{SceneUpdatePlan, UpdateKind};
use crate::canvas_wgpu::scene::{SceneRenderer, bounds::SceneAabb};

impl SceneUpdatePlan {
    pub(in crate::canvas_wgpu::scene) fn future_bounds_root(
        &self,
        current: &SceneRenderer,
    ) -> Option<SceneAabb> {
        match &self.kind {
            UpdateKind::Clean => current.bounds.root(),
            UpdateKind::Full(plan) => plan.bounds_root(),
            UpdateKind::FullInstances(plan) => plan.future_bounds_root(&current.bounds),
            UpdateKind::Delta(plan) => plan.future_bounds_root(),
        }
    }
}
