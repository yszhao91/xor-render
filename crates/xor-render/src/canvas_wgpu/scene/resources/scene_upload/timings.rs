//! 仅将同原Full计划的有限阶段投影到已有成功帧诊断。
use super::SceneResourcePlan;
use crate::production::SceneCpuPreparationDiagnostics;
mod geometry;
pub(super) use geometry::checkpoint as geometry_checkpoint;

#[derive(Clone, Copy, Default)]
pub(in crate::canvas_wgpu) struct FullSceneCpuTimings {
    pub geometry_with_paging_ns: u64,
    /// 同一原Full起点的三个边界；关闭或历史receipt为None，不产生额外时钟。
    pub geometry_checkpoints: Option<[u64; 3]>,
    pub bounds_visibility_ns: u64,
    pub material_normals_ns: u64,
    pub plan_ns: u64,
    pub preflight: super::FullScenePreflightTimings,
}
impl SceneResourcePlan {
    pub(in crate::canvas_wgpu) fn cpu_timings(&self) -> FullSceneCpuTimings {
        self.cpu_timings
    }
    pub(in crate::canvas_wgpu) fn preflight_timings_mut(
        &mut self,
    ) -> &mut super::FullScenePreflightTimings {
        &mut self.cpu_timings.preflight
    }
}
impl FullSceneCpuTimings {
    /// outer包含本次计划/提交；paging是geometry中的独立内项，禁止再次叠加进geometry。
    pub(in crate::canvas_wgpu) fn record(
        self,
        target: &mut SceneCpuPreparationDiagnostics,
        outer_ns: u64,
        commit_ns: u64,
        paging_ns: u64,
    ) {
        target.full_scene_domains_recorded = true;
        // 只减同一个候选mesh的分页计时；包含关系错误不能静默夹成零成本。
        let (geometry_ns, paging_overrun) =
            match self.geometry_with_paging_ns.checked_sub(paging_ns) {
                Some(value) => (value, 0),
                None => (0, paging_ns - self.geometry_with_paging_ns),
            };
        target.full_geometry_batch_plan_cpu_ns = geometry_ns;
        target.full_bounds_visibility_plan_cpu_ns = self.bounds_visibility_ns;
        target.full_material_normals_plan_cpu_ns = self.material_normals_ns;
        target.full_scene_commit_cpu_ns = commit_ns;
        target.geometry_paging_cpu_ns = paging_ns;
        self.preflight.record(target);
        target.full_geometry_stages = self.geometry_checkpoints.map(|boundaries| {
            geometry::project(
                boundaries,
                self.geometry_with_paging_ns,
                paging_ns,
                self.preflight.worker.is_some(),
            )
        });
        let known = geometry_ns
            .checked_add(self.bounds_visibility_ns)
            .and_then(|value| value.checked_add(self.material_normals_ns))
            .and_then(|value| value.checked_add(commit_ns))
            .and_then(|value| value.checked_add(paging_ns))
            .and_then(|value| {
                self.preflight
                    .checked_total()
                    .and_then(|n| value.checked_add(n))
            });
        let (other_ns, total_overrun) = match known {
            Some(value) if value <= outer_ns => (outer_ns - value, 0),
            Some(value) => (0, value - outer_ns),
            None => (0, u64::MAX),
        };
        target.full_scene_other_cpu_ns = other_ns;
        target.full_scene_domain_overrun_cpu_ns = paging_overrun.max(total_overrun);
    }
    /// 恢复Full沿本次计划的真实前置域，普通Full仍用原外层时钟。
    pub(in crate::canvas_wgpu) fn recovery_total_ns(self, commit_ns: u64) -> u64 {
        self.preflight
            .checked_total()
            .and_then(|n| n.checked_add(self.plan_ns))
            .and_then(|n| n.checked_add(commit_ns))
            .unwrap_or(u64::MAX)
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod worker_tests;
