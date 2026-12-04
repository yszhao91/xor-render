//! 唯一宿主时钟和原作者目录汇入粒子域，不复制source或实例表。
use super::*;
pub(super) fn plan(
    frame: &SceneFrame<'_>,
    device: &wgpu::Device,
    uploads: &FrameUploads<'_>,
    views: &FrameViewsPlan,
) -> Result<crate::canvas_wgpu::scene::ParticleFramePlan, CanvasRenderError> {
    frame.renderer.plan_scene_particles(
        device,
        uploads,
        frame.snapshot,
        views,
        frame.simulation_time_seconds,
    )
}
