//! 只借原SceneTables账本；不为Compute另开无限资源预算。
use super::SceneRenderer;
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn compute_texture_budget(
        &self,
    ) -> crate::canvas_wgpu::resource_budget::ResourceBudget {
        self.resident_texture_budget.clone()
    }
    pub(in crate::canvas_wgpu) fn compute_resource_budget(
        &self,
    ) -> crate::canvas_wgpu::resource_budget::ResourceBudget {
        self.instance_buffers.resource_budget().clone()
    }
}
