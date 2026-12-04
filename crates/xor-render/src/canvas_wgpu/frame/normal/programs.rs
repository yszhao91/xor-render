//! 作者程序与最终身份的单一提交边界；任何准入失败都不发布候选或录制Copy。
use crate::canvas_wgpu::{
    frame::SceneFrame,
    scene::{
        elapsed_ns, material_programs::AuthorSceneDemand, SceneProgramDemand, SceneUpdatePlan,
    },
    CanvasRenderError,
};

pub(super) async fn prepare_and_publish(
    frame: &mut SceneFrame<'_>,
    device: &wgpu::Device,
    scene: &mut SceneUpdatePlan,
    demand: SceneProgramDemand,
    author: AuthorSceneDemand,
) -> Result<u64, CanvasRenderError> {
    // 必须程序与所有实际旧读者先联合准入，再消耗最终Scene身份。
    let programs = frame
        .renderer
        .stage_scene_programs(device, demand, author)
        .await?;
    frame.ensure_source_available()?;
    #[cfg(test)]
    frame.renderer.test_check_program_final_admission()?;
    let scope_cpu_ns = if scene.changed() {
        let started = web_time::Instant::now();
        scene.admit_identity_scope()?;
        elapsed_ns(started)
    } else {
        0
    };
    frame.renderer.publish_scene_programs(programs);
    if let Some(timings) = scene.full_preflight_timings_mut() {
        timings.identity_scope_ns = scope_cpu_ns;
    }
    Ok(scope_cpu_ns)
}
