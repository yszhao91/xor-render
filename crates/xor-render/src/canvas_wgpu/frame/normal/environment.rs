//! 正常帧从原源/完成日志组装全局和局部环境只读计划，提交仍由原整帧事务负责。
use super::SceneFrame;
use crate::canvas_wgpu::{
    scene::{
        EnvironmentFramePlan, EnvironmentPlanInputs, EnvironmentPlanningBase, EnvironmentProbePlan,
        SceneProbeInputs, SceneSheenPlan,
    },
    uploads::FrameUploads,
    views::FrameViewsPlan,
    CanvasRenderError,
};
pub(super) fn global(
    frame: &SceneFrame<'_>,
    uploads: &FrameUploads<'_>,
    has_renderable_views: bool,
) -> Result<EnvironmentFramePlan, CanvasRenderError> {
    frame
        .renderer
        .plan_environment_frame(EnvironmentPlanInputs {
            assets: &frame.assets.environments,
            input: &frame.snapshot.environment,
            has_renderable_views,
            max_chunk_bytes: uploads.max_chunk_bytes(),
            base: EnvironmentPlanningBase::Current,
            environment_replay: uploads.environment_replay_snapshot(),
        })
}
pub(super) fn probes(
    frame: &SceneFrame<'_>,
    uploads: &FrameUploads<'_>,
    views: &FrameViewsPlan,
    environment: &EnvironmentFramePlan,
    sheen: &SceneSheenPlan,
) -> Result<EnvironmentProbePlan, CanvasRenderError> {
    frame
        .renderer
        .plan_scene_reflection_probes(SceneProbeInputs {
            scene: frame.snapshot,
            assets: frame.assets,
            views,
            environment,
            sheen,
            replay: uploads.environment_replay_snapshot(),
            max_chunk_bytes: uploads.max_chunk_bytes(),
            rebuild: false,
        })
}
