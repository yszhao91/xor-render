//! 全域暂存与Scatter容量准入；外层在程序候选成功后才准入最终身份并提交Copy。
use crate::canvas_wgpu::{
    scene::{elapsed_ns, SceneUpdatePlan},
    uploads::FrameUploads,
    CanvasRenderError,
};
use web_time::Instant;
pub(super) struct AdmissionTimings {
    pub initial: u64,
    pub delta: Option<u64>,
}
pub(super) fn prepare<const N: usize>(
    device: &wgpu::Device,
    uploads: &mut FrameUploads<'_>,
    scene_plan: &mut SceneUpdatePlan,
    uniform_staging: u64,
    texture_staging: u64,
    tail_parts: [u64; N],
) -> Result<AdmissionTimings, CanvasRenderError> {
    let overflow = || CanvasRenderError::UploadBudgetExceeded {
        requested_bytes: u64::MAX,
        reserved_bytes: uploads.reserved(),
        max_bytes: uploads.budget_bytes(),
    };
    let tail = tail_parts
        .into_iter()
        .try_fold(texture_staging, |bytes, part| bytes.checked_add(part))
        .ok_or_else(overflow)?;
    let initial_staging = uniform_staging
        .checked_add(scene_plan.staging_bytes())
        .ok_or_else(overflow)?;
    let scatter_staging = if scene_plan.is_delta() {
        Some(
            uniform_staging
                .checked_add(scene_plan.scatter_staging_bytes())
                .ok_or_else(overflow)?,
        )
    } else {
        None
    };
    // 首次完整prepare发生在bytes=0，纹理先写及后续所有域的尾部合同不丢失。
    uploads.set_tail_reserve(tail);
    let started = Instant::now();
    uploads.prepare(device, initial_staging)?;
    let initial_reserve_cpu_ns = elapsed_ns(started);
    let delta_capacity_cpu_ns = scatter_staging.map(|required| {
        let started = Instant::now();
        // 额外Scatter容量不获准时仍沿已经预留完整容量的Copy路线。
        uploads.prepare_scatter(device, required);
        initial_reserve_cpu_ns.saturating_add(elapsed_ns(started))
    });
    Ok(AdmissionTimings {
        initial: initial_reserve_cpu_ns,
        delta: delta_capacity_cpu_ns,
    })
}

/// 尝试阶段计时只在scope及程序整组成功后发布，失败保持原诊断。
pub(super) fn publish_timings(frame: &mut super::super::SceneFrame<'_>, timings: AdmissionTimings) {
    frame
        .renderer
        .preparation_mut()
        .upload_initial_reserve_replay_cpu_ns = timings.initial;
    if let Some(cpu_ns) = timings.delta {
        frame
            .renderer
            .preparation_mut()
            .delta_capacity_prepare_cpu_ns = cpu_ns;
    }
}
