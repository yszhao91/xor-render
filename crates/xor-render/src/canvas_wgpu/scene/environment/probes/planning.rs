//! 所有Ready/receipt只读一次；对源变化保留旧active完整作者packet到真正晋升。
use super::super::{
    state::EnvironmentState,
    streaming::{
        batch,
        types::{
            BatchInputs, BoundedQuota, CandidateProgressSnapshot, FRAME_EVALUATION_QUOTA,
            SOURCE_COPY_QUOTA,
        },
    },
};
use super::{
    plan::{CandidateAction, EnvironmentProbeInputs, EnvironmentProbePlan},
    state::ActiveProbe,
};
use crate::{canvas_scene::validate_reflection_probe_directory, canvas_wgpu::CanvasRenderError};

impl EnvironmentState {
    pub(in crate::canvas_wgpu) fn plan_reflection_probes(
        &self,
        inputs: EnvironmentProbeInputs<'_>,
    ) -> Result<EnvironmentProbePlan, CanvasRenderError> {
        validate_reflection_probe_directory(inputs.probes)
            .map_err(|e| CanvasRenderError::InvalidEnvironment { reason: e.reason })?;
        let mut plan = EnvironmentProbePlan {
            staging_bytes: 0,
            new_capacity_bytes: 0,
            evaluation_count: 0,
            source_copy_bytes: 0,
            active_changed: false,
            render: inputs.has_views,
            active: self.probes.active.clone(),
            action: CandidateAction::Keep,
            progress: None,
            batch: None,
            rows: None,
            access: None,
            diagnostics: Default::default(),
            parameters: None,
            shrink_parameters: false,
            base_parameters: super::packet::future_parameters(self, inputs.environment),
            packet_lease: None,
            retry_candidate_parameters: false,
        };
        if !inputs.has_views {
            plan.diagnostics = self.probes.diagnostics.clone();
            plan.diagnostics.recipe_count = 0;
            plan.diagnostics.evaluation_count = 0;
            plan.diagnostics.source_copy_bytes = 0;
            plan.diagnostics.params_copy_bytes = 0;
            return Ok(plan);
        }
        let enabled = inputs.probes.iter().any(|p| p.enabled);
        if enabled {
            self.capabilities.require_cook()?;
        }
        let selected = super::selection::selected(self, inputs.probes, inputs.assets)?;
        for (slot, selection) in selected.iter().enumerate() {
            if let Some((author, asset)) = *selection {
                if plan.active[slot]
                    .as_ref()
                    .is_some_and(|a| a.author.id != author.id)
                {
                    plan.active[slot] = None;
                }
                if let Some(active) = &mut plan.active[slot] {
                    if super::selection::same_author_source(&active.asset, asset) {
                        active.author = author.clone();
                    }
                }
                if let Some(version) = super::selection::ready_version(self, asset) {
                    plan.active[slot] = Some(ActiveProbe {
                        author: author.clone(),
                        version,
                        asset: asset.clone(),
                    });
                }
            } else {
                let keep_old = inputs.probes.get(slot).is_some_and(|p| {
                    p.enabled
                        && plan.active[slot]
                            .as_ref()
                            .is_some_and(|a| a.author.id == p.id)
                });
                if !keep_old {
                    plan.active[slot] = None;
                }
            }
        }
        let candidate = self.probes.candidate.as_ref();
        if let Some(candidate) = candidate {
            let matching = selected[candidate.slot]
                .is_some_and(|(_, a)| candidate.work.asset.shares_source_with(a));
            if !matching || inputs.rebuild {
                plan.action = CandidateAction::Retire;
            } else {
                let progress = candidate.work.progress();
                plan.progress = Some(progress);
                if candidate
                    .work
                    .complete(progress, candidate.work.parameter_receipt.is_completed())
                {
                    let (author, asset) = selected[candidate.slot].expect("同版候选已核selected");
                    plan.active[candidate.slot] = Some(ActiveProbe {
                        author: author.clone(),
                        version: candidate.work.current.version.clone(),
                        asset: asset.clone(),
                    });
                    plan.action = CandidateAction::Promote;
                } else {
                    plan.retry_candidate_parameters =
                        candidate.work.parameter_receipt.is_cancelled_or_idle();
                }
            }
        }
        // global与Sheen先占同一个额度；不把每个probe分别给4Mi/8Mi。
        let used_evaluations = inputs
            .environment
            .evaluation_count
            .checked_add(inputs.other_evaluations)
            .ok_or(CanvasRenderError::EnvironmentCapacityOverflow)?;
        let available = FRAME_EVALUATION_QUOTA.saturating_sub(used_evaluations);
        if candidate.is_none()
            && inputs.environment.evaluation_count == 0
            && !super::selection::global_candidate_pending(self, inputs.environment)
            && self.dfg.as_ref().is_none_or(|d| d.completion.is_ready())
        {
            for n in 0..2 {
                let slot = (self.probes.next_slot + n) % 2;
                let Some((_author, asset)) = selected[slot] else {
                    continue;
                };
                if plan.active[slot]
                    .as_ref()
                    .is_some_and(|a| super::selection::same_author_source(&a.asset, asset))
                {
                    continue;
                }
                if let Some((new, capacity)) = self.admit_probe_source(asset)? {
                    plan.new_capacity_bytes += capacity;
                    plan.progress = Some(CandidateProgressSnapshot::default());
                    plan.action = CandidateAction::Install { slot, plan: new };
                    break;
                } else {
                    plan.diagnostics.waiting_for_budget = true;
                }
            }
        }
        let cook = match &plan.action {
            CandidateAction::Install { plan, .. } => {
                Some((&plan.recipes, plan.layout.source_extent))
            }
            CandidateAction::Keep => candidate.map(|c| {
                (
                    &c.work.current.scratch.as_ref().expect("候选持scratch").plan,
                    c.work.current.version.layout.source_extent,
                )
            }),
            _ => None,
        };
        if let Some((recipes, source_extent)) = cook {
            // 原全局计划当帧有source Copy时也不能再新增probe源片。
            let parent_copy = super::selection::planned_source_bytes(inputs.environment);
            let source_budget = SOURCE_COPY_QUOTA.saturating_sub(parent_copy);
            let progress = plan.progress.expect("候选进度已固定");
            let remaining_work_fits = if progress.source_rows_completed < source_extent[1] {
                let row = (u64::from(source_extent[0]) * 8).div_ceil(256) * 256;
                !inputs.replay.has_source_journal
                    && source_budget.saturating_sub(inputs.replay.source_bytes) >= row
            } else {
                recipes
                    .recipes
                    .get(progress.recipe_prefix_completed)
                    .is_none_or(|r| r.evaluations <= available)
            };
            if remaining_work_fits && inputs.replay.source_bytes <= source_budget {
                plan.batch = batch::select(BatchInputs {
                    progress,
                    replay: inputs.replay,
                    recipes,
                    source_extent,
                    max_chunk_bytes: inputs.max_chunk_bytes,
                    limits: &self.capabilities.limits,
                    quota: BoundedQuota {
                        source_copy_bytes: source_budget,
                        frame_evaluations: available,
                    },
                    has_renderable_views: true,
                })?;
            }
        }
        self.finish_probe_plan(plan, inputs)
    }
}
