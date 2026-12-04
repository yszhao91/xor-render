//! 恢复图最后追加真实粒子候选，不清已提交旧owner或伪造cold previous。
use super::super::{SceneRenderer, particles::ParticleFramePlan};
use super::SceneRecoveryPlan;
impl SceneRecoveryPlan {
    pub(in crate::canvas_wgpu) fn extend_particle_graph(
        &mut self,
        renderer: &SceneRenderer,
        particles: &ParticleFramePlan,
    ) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
        let old = std::mem::replace(&mut self.graph, super::super::SceneFrameGraphPlan::NoRender);
        self.graph = renderer.plan_particle_frame_graph(old, particles)?;
        Ok(())
    }
}
