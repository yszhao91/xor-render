//! 消费前置场景计划并更新标记；不再晚期规划、prepare或追加预算分支。
use super::SceneFrame;
use crate::canvas_wgpu::{
    scene::{elapsed_ns, SceneUpdatePlan},
    uploads::FrameUploads,
};
use web_time::Instant;

pub(super) fn commit(
    frame: &mut SceneFrame<'_>,
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    uploads: &mut FrameUploads<'_>,
    plan: SceneUpdatePlan,
    scene_preflight_cpu_ns: u64,
) {
    let paging_cpu_ns = plan.geometry_paging_cpu_ns();
    let full_timings = plan.full_cpu_timings();
    let changed = plan.changed();
    let updates_lighting = plan.updates_lighting();
    let started = changed.then(Instant::now);
    frame.renderer.commit_scene_update(
        device,
        encoder,
        uploads,
        frame.snapshot,
        frame.gizmo_mode,
        plan,
    );
    frame.renderer.preparation_mut().geometry_paging_cpu_ns = paging_cpu_ns;
    if changed {
        *frame.scene_dirty = false;
        frame.pending_instances.clear();
        if updates_lighting {
            // Full及FullInstances已刷新灯光，局部Delta沿原独立lighting dirty路线。
            *frame.lighting_dirty = false;
        }
    }
    if let Some(started) = started {
        // 前置规划和scope并未因移出本函数而从整体Scene CPU诊断消失。
        let commit_cpu_ns = elapsed_ns(started);
        let total_cpu_ns = scene_preflight_cpu_ns.saturating_add(commit_cpu_ns);
        let diagnostics = frame.renderer.preparation_mut();
        diagnostics.scene_resources_cpu_ns = total_cpu_ns;
        if let Some(timings) = full_timings {
            timings.record(diagnostics, total_cpu_ns, commit_cpu_ns, paging_cpu_ns);
        }
    }
    if *frame.lighting_dirty {
        let started = Instant::now();
        frame.renderer.update_lighting(frame.snapshot);
        *frame.lighting_dirty = false;
        frame.renderer.preparation_mut().lighting_update_cpu_ns = elapsed_ns(started);
    }
}
