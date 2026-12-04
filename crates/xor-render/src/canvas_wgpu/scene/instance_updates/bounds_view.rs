//! 未来根只读getter；Delta已在纯计划阶段求一次，热getter不重新归并。
use super::super::bounds::SceneAabb;
use super::{DeltaInstancePlan, FullInstancePlan, SceneBounds};

impl DeltaInstancePlan {
    pub(in crate::canvas_wgpu::scene) fn future_bounds_root(&self) -> Option<SceneAabb> {
        self.future_root
    }
}
impl FullInstancePlan {
    pub(in crate::canvas_wgpu::scene) fn future_bounds_root(
        &self,
        current: &SceneBounds,
    ) -> Option<SceneAabb> {
        self.bounds
            .as_ref()
            .map_or_else(|| current.root(), SceneBounds::root)
    }
}
