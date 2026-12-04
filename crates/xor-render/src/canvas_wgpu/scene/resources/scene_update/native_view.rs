//! 未来Scene几何的窄能力投影；Frame不越过scene私有CPU存储。
use super::SceneUpdatePlan;
use crate::canvas_wgpu::scene::SceneRenderer;
impl SceneUpdatePlan {
    pub(in crate::canvas_wgpu) fn has_visual_feedback(&self, renderer: &SceneRenderer) -> bool {
        self.mesh(renderer).batches.iter().any(|b| {
            b.draw_domain == super::super::super::mesh::SceneDrawDomain::VisualFeedback
                && !b.indices.is_empty()
        })
    }
    pub(in crate::canvas_wgpu) fn has_authored_lines(&self, renderer: &SceneRenderer) -> bool {
        self.mesh(renderer).has_authored_lines
    }
}
