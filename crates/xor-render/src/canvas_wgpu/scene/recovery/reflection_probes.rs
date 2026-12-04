//! 恢复最后扩展真实Probe资源；所有其它图扩展结束后再保存同paid owners。
use super::SceneRecoveryPlan;
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::ResourceLease,
    scene::{SceneFrameGraphPlan, SceneRenderer},
    uploads::ReflectionProbeReplayWrite,
};
impl SceneRecoveryPlan {
    pub(in crate::canvas_wgpu) fn extend_reflection_probe_graph(
        &mut self,
        renderer: &SceneRenderer,
        replay: &[ReflectionProbeReplayWrite],
    ) -> Result<Vec<ResourceLease>, CanvasRenderError> {
        let graph = std::mem::replace(&mut self.graph, SceneFrameGraphPlan::NoRender);
        let (graph, owners) = renderer.plan_reflection_probe_frame_graph(
            graph,
            &self.probes,
            &self.environment,
            replay,
        )?;
        self.graph = graph;
        Ok(owners)
    }
}
