//! 未来几何Buffer的真实票据，只借同批计划；不用容量伪造allocation。
use super::{SceneUpdatePlan, UpdateKind};
use crate::canvas_wgpu::{resource_budget::ResourceLease, scene::SceneRenderer};
impl SceneUpdatePlan {
    pub(in crate::canvas_wgpu) fn skin_rest_lease<'a>(
        &'a self,
        current: &'a SceneRenderer,
        slot: usize,
    ) -> &'a ResourceLease {
        match &self.kind {
            UpdateKind::Full(plan) => plan.skin_rest_lease(slot),
            _ => current.geometry_pages.skin_rest_lease(slot),
        }
    }
}
