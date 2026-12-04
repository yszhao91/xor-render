//! Probe与原Scene快照/完整源目录同次读取；正常恢复共用一个原EnvironmentState。
use super::super::{EnvironmentFramePlan, SceneSheenPlan};
use super::{EnvironmentProbeInputs, EnvironmentProbePlan};
use crate::{
    canvas_scene::CanvasSceneSnapshot,
    canvas_wgpu::{
        CanvasRenderError,
        scene::SceneRenderer,
        uploads::{EnvironmentReplaySnapshot, FrameUploads},
        views::FrameViewsPlan,
    },
    production::RenderAssetSnapshot,
};

pub(in crate::canvas_wgpu) struct SceneProbeInputs<'a> {
    pub scene: &'a CanvasSceneSnapshot,
    pub assets: &'a RenderAssetSnapshot,
    pub views: &'a FrameViewsPlan,
    pub environment: &'a EnvironmentFramePlan,
    pub sheen: &'a SceneSheenPlan,
    pub replay: EnvironmentReplaySnapshot,
    pub max_chunk_bytes: u64,
    pub rebuild: bool,
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_scene_reflection_probes(
        &self,
        inputs: SceneProbeInputs<'_>,
    ) -> Result<EnvironmentProbePlan, CanvasRenderError> {
        self.environment
            .plan_reflection_probes(EnvironmentProbeInputs {
                probes: &inputs.scene.reflection_probes,
                assets: &inputs.assets.environments,
                environment: inputs.environment,
                other_evaluations: inputs.sheen.evaluation_count(),
                replay: inputs.replay,
                max_chunk_bytes: inputs.max_chunk_bytes,
                has_views: inputs.views.has_renderable_views(),
                rebuild: inputs.rebuild,
            })
    }
    pub(in crate::canvas_wgpu) fn commit_scene_reflection_probes(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: EnvironmentProbePlan,
    ) {
        self.environment
            .commit_reflection_probes(device, queue, encoder, uploads, plan);
    }
}
