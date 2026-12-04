//! 将下一批实际范围、完整参数COW和joint staging固定；提交没有第二预算点。
use super::super::{
    budget::admit,
    state::EnvironmentState,
    streaming::{access::plan_access, types::BatchRange, upload_plan::plan_source_rows},
};
use super::{
    parameters::{ProbeParameters, ProbeRow},
    plan::{CandidateAction, EnvironmentProbeInputs, EnvironmentProbePlan},
};
use crate::canvas_wgpu::CanvasRenderError;

impl EnvironmentState {
    pub(super) fn finish_probe_plan(
        &self,
        mut plan: EnvironmentProbePlan,
        inputs: EnvironmentProbeInputs<'_>,
    ) -> Result<EnvironmentProbePlan, CanvasRenderError> {
        if let Some(batch) = &plan.batch {
            let (recipes, extent, payload) = match &plan.action {
                CandidateAction::Install { plan, .. } => (
                    &plan.recipes,
                    plan.layout.source_extent,
                    plan.asset.rgba16f_le().len(),
                ),
                _ => {
                    let c = &self.probes.candidate.as_ref().expect("同版候选已固定").work;
                    (
                        &c.current.scratch.as_ref().expect("未完成scratch").plan,
                        c.current.version.layout.source_extent,
                        c.asset.rgba16f_le().len(),
                    )
                }
            };
            plan.access = Some(plan_access(
                recipes,
                plan.progress.expect("固定进度"),
                batch.range,
            )?);
            if let BatchRange::SourceRows {
                origin_y,
                row_count,
            } = batch.range
            {
                plan.rows = Some(plan_source_rows(
                    extent,
                    origin_y..origin_y + row_count,
                    payload as u64,
                    &self.capabilities.limits,
                    inputs.max_chunk_bytes,
                )?);
            }
            plan.staging_bytes = batch.staging_bytes;
            plan.source_copy_bytes = batch.source_copy_bytes;
            plan.evaluation_count = batch.evaluation_count;
        }
        if matches!(plan.action, CandidateAction::Install { .. }) || plan.retry_candidate_parameters
        {
            plan.staging_bytes = plan
                .staging_bytes
                .checked_add(72)
                .ok_or(CanvasRenderError::EnvironmentCapacityOverflow)?;
        }
        let enabled = inputs.probes.iter().any(|p| p.enabled);
        if enabled {
            let mut packet = ProbeParameters {
                environment: plan.base_parameters,
                header: [inputs.probes.len() as u32, 0, 0, 0],
                probes: [ProbeRow::default(); 2],
            };
            for (slot, active) in plan.active.iter().enumerate() {
                if let Some(active) = active {
                    packet.probes[slot] = ProbeRow::new(
                        &active.author,
                        true,
                        (super::super::layout::PREFILTER_MIPS - 1) as f32,
                    )?;
                }
            }
            plan.active_changed = self.probes.packet.as_ref() != Some(&packet);
            let retry = self
                .probes
                .packet_receipt
                .as_ref()
                .is_some_and(|r| r.is_cancelled_or_idle());
            if plan.active_changed
                || inputs.rebuild
                || retry
                || super::packet::parent_replaces_parameters(inputs.environment)
            {
                plan.packet_lease = admit(&self.budget, &[304])?.pop();
                plan.new_capacity_bytes = plan
                    .new_capacity_bytes
                    .checked_add(304)
                    .ok_or(CanvasRenderError::EnvironmentCapacityOverflow)?;
                plan.staging_bytes = plan
                    .staging_bytes
                    .checked_add(312)
                    .ok_or(CanvasRenderError::EnvironmentCapacityOverflow)?;
            }
            plan.parameters = Some(packet);
        } else if self.probes.packet.is_some() {
            plan.shrink_parameters = true;
            plan.active_changed = true;
            plan.packet_lease = admit(&self.budget, &[64])?.pop();
            plan.new_capacity_bytes = plan
                .new_capacity_bytes
                .checked_add(64)
                .ok_or(CanvasRenderError::EnvironmentCapacityOverflow)?;
            plan.staging_bytes = plan
                .staging_bytes
                .checked_add(72)
                .ok_or(CanvasRenderError::EnvironmentCapacityOverflow)?;
        }
        plan.diagnostics = super::diagnostics::planned(&plan, &inputs);
        Ok(plan)
    }
}
