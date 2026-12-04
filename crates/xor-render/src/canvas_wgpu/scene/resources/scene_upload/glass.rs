//! 实际未来采样凭证在业务提交前借用。
impl super::SceneResourcePlan {
    pub(in crate::canvas_wgpu::scene) fn glass_graph_buffers(
        &self,
    ) -> std::sync::Arc<[crate::production::GlassGraphBuffer]> {
        self.material_binding_plan.glass_graph_buffers()
    }
}
