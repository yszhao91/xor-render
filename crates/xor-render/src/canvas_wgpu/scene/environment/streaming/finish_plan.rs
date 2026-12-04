//! 将真实源载荷、局部访问与整帧暂存固定到已获准计划；commit无二次可失败验证。
use super::super::{
    layout::capacity_overflow,
    plan::{EnvironmentFramePlan, PlanAction},
    state::EnvironmentState,
};
use super::{
    access,
    plan::{BoundedFramePlan, CandidateAction},
    types::BatchRange,
    upload_plan::plan_source_rows,
};
use crate::canvas_wgpu::CanvasRenderError;

impl EnvironmentState {
    pub(super) fn finish_bounded_plan(
        &self,
        mut plan: BoundedFramePlan,
        initial_capacity: u64,
    ) -> Result<EnvironmentFramePlan, CanvasRenderError> {
        let mut staging = plan.parameters.staging_bytes();
        let mut capacity = initial_capacity;
        if plan.parameters.lease.is_some() {
            capacity = capacity.checked_add(64).ok_or_else(capacity_overflow)?;
        }
        if matches!(plan.action, CandidateAction::Install(_)) || plan.retry_candidate_parameters {
            staging = staging.checked_add(72).ok_or_else(capacity_overflow)?;
        }
        let (evaluations, count) = if let Some(batch) = &plan.batch {
            let progress = plan.progress.expect("当批必须固定完成快照");
            let (recipes, extent, payload) = match &plan.action {
                CandidateAction::Install(new) => (
                    &new.recipes,
                    new.layout.source_extent,
                    new.asset.rgba16f_le().len(),
                ),
                _ => {
                    let candidate = self.stream.candidate.as_ref().expect("旧候选当批固定");
                    let scratch = candidate
                        .current
                        .scratch
                        .as_ref()
                        .expect("未完成当批持scratch");
                    (
                        &scratch.plan,
                        candidate.current.version.layout.source_extent,
                        candidate.asset.rgba16f_le().len(),
                    )
                }
            };
            plan.access = Some(access::plan_access(recipes, progress, batch.range)?);
            if let BatchRange::SourceRows {
                origin_y,
                row_count,
            } = batch.range
            {
                let end = origin_y
                    .checked_add(row_count)
                    .ok_or_else(capacity_overflow)?;
                let rows = plan_source_rows(
                    extent,
                    origin_y..end,
                    payload as u64,
                    &self.capabilities.limits,
                    plan.max_chunk_bytes,
                )?;
                debug_assert_eq!(rows.padded_bytes, batch.source_copy_bytes);
                debug_assert_eq!(rows.staging_bytes, batch.staging_bytes);
                plan.rows = Some(rows);
            }
            plan.batch_id = self.stream.next_batch;
            self.stream
                .next_batch
                .checked_add(1)
                .ok_or_else(capacity_overflow)?;
            staging = staging
                .checked_add(batch.staging_bytes)
                .ok_or_else(capacity_overflow)?;
            (batch.evaluation_count, batch.recipe_count)
        } else {
            (0, 0)
        };
        Ok(EnvironmentFramePlan {
            staging_bytes: staging,
            new_capacity_bytes: capacity,
            evaluation_count: evaluations,
            recipe_count: count,
            cook_required: count != 0,
            action: PlanAction::Bounded(Box::new(plan)),
        })
    }
}
