//! 正常帧只借唯一Host时钟与同未来mesh，不另建动画状态。
use super::SceneFrame;
use crate::canvas_wgpu::{
    scene::{SceneUpdatePlan, WindFramePlan},
    uploads::FrameUploads,
    views::FrameViewsPlan,
    CanvasRenderError,
};
pub(super) fn plan(
    frame: &SceneFrame<'_>,
    device: &wgpu::Device,
    uploads: &FrameUploads<'_>,
    scene: &SceneUpdatePlan,
    views: &FrameViewsPlan,
) -> Result<WindFramePlan, CanvasRenderError> {
    frame
        .renderer
        .plan_scene_wind(device, uploads, scene, views, frame.simulation_time_seconds)
        .map(|plan| plan.follow_weather(&frame.snapshot.environment))
}
