//! 同未来场景与宿主尺寸的历史准入；帧入口只组织顺序，不承载域参数装配。
use super::SceneFrame;
use crate::canvas_wgpu::{
    CanvasRenderError, WgpuCanvasTarget,
    scene::{SceneTemporalPlan, SceneUpdatePlan, TemporalColorInputs, TemporalFrameInputs},
    uploads::FrameUploads,
    views::FrameViewsPlan,
};
pub(super) fn plan(
    frame: &mut SceneFrame<'_>,
    target: &WgpuCanvasTarget<'_>,
    uploads: &FrameUploads<'_>,
    scene: &SceneUpdatePlan,
    views: &FrameViewsPlan,
    shading_changed: bool,
) -> Result<SceneTemporalPlan, CanvasRenderError> {
    frame.renderer.plan_scene_temporal(
        target.device,
        uploads,
        scene,
        TemporalFrameInputs {
            views,
            world: frame.world_frame,
            vertex_storage: frame.temporal_vertex_storage,
            color: TemporalColorInputs {
                cloud: frame.renderer.cloud_history(
                    &frame.snapshot.environment,
                    views,
                    frame.simulation_time_seconds,
                ),
                host_extent: [target.width, target.height],
                shading_changed,
            },
        },
    )
}
