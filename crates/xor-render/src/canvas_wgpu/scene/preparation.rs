//! 帧入口只传阶段事实，资源统计的所有者仍为 SceneRenderer。
use super::SceneRenderer;
use crate::production::SceneCpuPreparationDiagnostics;
use web_time::Instant;

pub(in crate::canvas_wgpu) fn elapsed_ns(started: Instant) -> u64 {
    started.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64
}

impl SceneRenderer {
    /// 每次编码尝试独立计时；错误不会覆盖最近成功帧的诊断。
    pub(in crate::canvas_wgpu) fn begin_cpu_preparation(&mut self) {
        self.pending_resource_updates.preparation = SceneCpuPreparationDiagnostics {
            recorded: true,
            ..Default::default()
        };
    }
    pub(in crate::canvas_wgpu) fn preparation_mut(
        &mut self,
    ) -> &mut SceneCpuPreparationDiagnostics {
        &mut self.pending_resource_updates.preparation
    }
}
