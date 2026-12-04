//! Count借同版LOD原分配；active目录使用已获准逐视图参数。
use super::SceneLodPlan;
use crate::canvas_wgpu::{resource_budget::ResourceLease, scene::SceneRenderer};

impl SceneLodPlan {
    pub(in crate::canvas_wgpu::scene) fn draw_count_args_lease<'a>(
        &'a self,
        current: &'a SceneRenderer,
    ) -> Option<&'a ResourceLease> {
        self.replacement
            .as_ref()
            .map(|plan| plan.draw_count_args_lease())
            .or_else(|| current.lod.as_ref().map(|lod| lod.draw_count_args().1))
    }

    pub(in crate::canvas_wgpu::scene) fn draw_count_view_active(&self, slot: usize) -> bool {
        self.params.iter().any(|(view, _)| *view == slot)
    }
}
