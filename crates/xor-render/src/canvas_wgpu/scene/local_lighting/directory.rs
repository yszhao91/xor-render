//! 可选优化先共同准入。无法容纳新布局时退原完整XY∩Z，不改变合法作者灯。
use super::super::{
    SceneRenderer,
    light_clusters::{ClusterPlan, DirectoryLayout, DirectoryStage},
};
use super::{LightPlanningBase, reserve_lighting};
use crate::canvas_wgpu::{CanvasRenderError, resource_budget::ResourceReservation};

impl SceneRenderer {
    pub(super) fn admit_light_directory(
        &self,
        limits: &wgpu::Limits,
        baseline: &[ClusterPlan],
        table_bytes: u64,
        table_reallocated: bool,
        base: LightPlanningBase,
        directory_enabled: bool,
    ) -> Result<(Vec<ClusterPlan>, Vec<bool>, ResourceReservation), CanvasRenderError> {
        let mut candidate = baseline.to_vec();
        let mut word_steps = 0_u64;
        for plan in &mut candidate {
            if !directory_enabled {
                break;
            }
            if let Ok(layout) = DirectoryLayout::new(limits, *plan) {
                let steps = u64::from(layout.cells) * u64::from(plan.words) * 2;
                word_steps += steps;
                if word_steps > super::super::light_clusters::MAX_TILE_ATOMIC_WRITES {
                    continue;
                }
                if let Some(added) = layout.added_bytes(*plan) {
                    if let Some(total) = plan.resident_bytes.checked_add(added) {
                        plan.mask_bytes = layout.mask_bytes;
                        plan.resident_bytes = total;
                        plan.directory = Some(layout);
                    }
                }
            }
        }
        let admit = |plans: &[ClusterPlan]| {
            let mut bytes = table_bytes;
            let mut reused = Vec::with_capacity(plans.len());
            for (slot, plan) in plans.iter().enumerate() {
                let reuse = !base.rebuilding()
                    && !table_reallocated
                    && self
                        .local_lighting
                        .views
                        .get(slot)
                        .is_some_and(|v| v.can_reuse(*plan, &self.local_lighting.table.buffer));
                if !reuse {
                    bytes = super::plan::checked_capacity(bytes, plan.resident_bytes)?;
                }
                reused.push(reuse);
            }
            reserve_lighting(&self.local_lighting.budget, bytes).map(|r| (reused, r))
        };
        if candidate.iter().any(|p| p.directory.is_some()) {
            if let Ok((reused, reservation)) = admit(&candidate) {
                return Ok((candidate, reused, reservation));
            }
        }
        let (reused, reservation) = admit(baseline)?;
        Ok((baseline.to_vec(), reused, reservation))
    }

    /// 新stage逐view用同版静态布局与真实票据；没有目录不发虚假命令。
    pub(in crate::canvas_wgpu::scene) fn encode_local_light_directory(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        stage: DirectoryStage,
    ) -> crate::production::RenderWorkStats {
        let mut total = crate::production::RenderWorkStats::default();
        for view in &self.local_lighting.views {
            if let (Some(layout), Some(resources)) = (view.plan.directory, &view.directory) {
                let program = self
                    .local_lighting
                    .directory_program
                    .as_ref()
                    .expect("目录四PSO在业务提交前已获准");
                let work = program.encode(encoder, resources, layout, stage);
                total.compute_dispatches += work.compute_dispatches;
                total.pipeline_bind_calls += work.pipeline_bind_calls;
                total.resource_bind_calls += work.resource_bind_calls;
            }
        }
        total
    }
}
