//! 图已随完整资源计划获准；执行只建立真实照明绑定，不重新解释未来状态。
use super::SceneRenderer;

impl SceneRenderer {
    pub(super) fn prepare_environment_execution(&mut self, device: &wgpu::Device) -> u32 {
        debug_assert_eq!(
            self.graph
                .passes()
                .contains(&crate::production::ProductionPass::EnvironmentCook),
            self.environment.cook_required(),
            "提交后的实际Cook工作必须等于提交前获准帧图"
        );
        debug_assert_eq!(self.graph.occlusion_state(), self.occlusion_graph_state());
        debug_assert_eq!(
            self.graph.environment_batch(),
            self.environment.graph_batch_plan().as_ref()
        );
        self.ensure_lighting_bindings(device) + self.ensure_sky_bindings(device)
    }
}
