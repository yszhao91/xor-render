//! 完整未来Scene原票据/边界借用，无GPU创建或第二场景目录。
use super::SceneResourcePlan;
use crate::canvas_wgpu::{resource_budget::ResourceLease, scene::bounds::SceneAabb};
impl SceneResourcePlan {
    pub(in crate::canvas_wgpu::scene) fn hlod_bound(&self, index: usize) -> Option<SceneAabb> {
        self.bounds.hlod_world_at(index, None)
    }
    pub(in crate::canvas_wgpu::scene) fn hlod_catalog_lease(&self) -> Option<&ResourceLease> {
        self.visibility_plan
            .as_ref()
            .map(|p| p.hlod_catalog_lease())
    }
}
