//! 四路线的HLOD同版借用；源码和GPU实际分配由原获准计划拥有。
use super::{SceneUpdatePlan, UpdateKind};
use crate::canvas_wgpu::{
    resource_budget::ResourceLease,
    scene::{SceneRenderer, bounds::SceneAabb},
};
impl SceneUpdatePlan {
    pub(in crate::canvas_wgpu::scene) fn hlod_bound(
        &self,
        current: &SceneRenderer,
        index: usize,
    ) -> Option<SceneAabb> {
        match &self.kind {
            UpdateKind::Full(p) => p.hlod_bound(index),
            UpdateKind::FullInstances(p) => p.hlod_bound(&current.bounds, index),
            UpdateKind::Delta(p) => p.hlod_bound(&current.bounds, index),
            UpdateKind::Clean => current.bounds.hlod_world_at(index, None),
        }
    }
    pub(in crate::canvas_wgpu::scene) fn hlod_catalog_lease<'a>(
        &'a self,
        current: &'a SceneRenderer,
    ) -> Option<&'a ResourceLease> {
        match &self.kind {
            UpdateKind::Full(p) => p.hlod_catalog_lease(),
            _ => current
                .visibility
                .as_ref()
                .and_then(|v| v.scene.as_ref())
                .map(|v| v.hlod_catalog().1),
        }
    }
}
