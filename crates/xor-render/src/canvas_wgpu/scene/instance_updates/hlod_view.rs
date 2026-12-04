//! 两种实例快路径保持同一未来边界版本，不借旧proxy union认证本帧cut。
use super::{DeltaInstancePlan, FullInstancePlan, SceneBounds};
use crate::canvas_wgpu::scene::bounds::SceneAabb;
impl DeltaInstancePlan {
    pub(in crate::canvas_wgpu::scene) fn hlod_bound(
        &self,
        current: &SceneBounds,
        index: usize,
    ) -> Option<SceneAabb> {
        current.hlod_world_at(index, Some(&self.bounds))
    }
}
impl FullInstancePlan {
    pub(in crate::canvas_wgpu::scene) fn hlod_bound(
        &self,
        current: &SceneBounds,
        index: usize,
    ) -> Option<SceneAabb> {
        self.bounds
            .as_ref()
            .unwrap_or(current)
            .hlod_world_at(index, None)
    }
}
