//! 新C延期时依然选择旧B；完成过期B可独立退役，不发布半成品。
use super::super::{
    plan::{EnvironmentFramePlan, EnvironmentPlanInputs},
    state::EnvironmentState,
    types::EnvironmentSourceIdentity,
};
use super::{
    admission::CandidateAdmission,
    batch,
    parameters::ParameterPlan,
    plan::{BoundedFramePlan, CandidateAction},
    planning::parameters,
    types::{BatchInputs, BoundedQuota, CandidateProgressSnapshot},
};
use crate::{
    canvas_scene::EnvironmentMode, canvas_wgpu::CanvasRenderError,
    production::EnvironmentParameters,
};

impl EnvironmentState {
    pub(super) fn plan_bounded_hdr(
        &self,
        inputs: EnvironmentPlanInputs<'_>,
        mut plan: BoundedFramePlan,
        old_parameters: EnvironmentParameters,
    ) -> Result<EnvironmentFramePlan, CanvasRenderError> {
        self.capabilities.require_cook()?;
        let asset = self.selected_asset(&inputs)?;
        let identity = EnvironmentSourceIdentity::new(asset);
        let wanted = parameters(inputs.input, EnvironmentMode::HdrIbl)?;
        plan.desired = Some(identity.clone());
        let candidate_matches = self
            .stream
            .candidate
            .as_ref()
            .is_some_and(|candidate| candidate.current.version.source == identity);
        if candidate_matches && plan.candidate_complete {
            let candidate = self.stream.candidate.as_ref().expect("发布对象固定");
            plan.action = CandidateAction::Promote;
            plan.retry_candidate_parameters = false;
            plan.parameters =
                ParameterPlan::new(&self.budget, candidate.current.parameters, wanted, false)?;
            plan.mode = EnvironmentMode::HdrIbl;
            return self.finish_bounded_plan(plan, 0);
        }
        let active_matches = self
            .hdr
            .as_ref()
            .is_some_and(|active| active.version.source == identity);
        let visible_mode = if self.hdr.is_some() {
            EnvironmentMode::HdrIbl
        } else {
            EnvironmentMode::Preview
        };
        let visible_parameters = if visible_mode == EnvironmentMode::HdrIbl {
            wanted
        } else {
            parameters(inputs.input, visible_mode)?
        };
        plan.mode = visible_mode;
        // 无bank冷启动由已准入new candidate一次mapped初始化可见fallback，避免多造64B。
        plan.parameters = if self.bank.is_none() {
            ParameterPlan {
                parameters: visible_parameters,
                lease: None,
            }
        } else {
            ParameterPlan::new(
                &self.budget,
                old_parameters,
                visible_parameters,
                plan.rebuild
                    || self
                        .stream
                        .active_parameter_receipt
                        .as_ref()
                        .is_some_and(|receipt| receipt.is_cancelled_or_idle()),
            )?
        };
        if active_matches {
            plan.action = CandidateAction::Retire;
            plan.retry_candidate_parameters = false;
            return self.finish_bounded_plan(plan, 0);
        }
        let mut capacity = 0;
        if !candidate_matches {
            match self.admit_candidate(
                asset,
                wanted,
                visible_parameters,
                inputs.environment_replay.has_source_journal,
            )? {
                CandidateAdmission::Install {
                    plan: new,
                    capacity: bytes,
                    minimum,
                    descriptor,
                } => {
                    plan.request_descriptor = Some(descriptor);
                    capacity = bytes;
                    plan.minimum_required = minimum;
                    plan.batch = batch::select(BatchInputs {
                        progress: CandidateProgressSnapshot::default(),
                        replay: inputs.environment_replay,
                        recipes: &new.recipes,
                        source_extent: new.layout.source_extent,
                        max_chunk_bytes: inputs.max_chunk_bytes,
                        limits: &self.capabilities.limits,
                        quota: BoundedQuota::default(),
                        has_renderable_views: true,
                    })?;
                    plan.progress = Some(CandidateProgressSnapshot::default());
                    plan.action = CandidateAction::Install(new);
                    plan.retry_candidate_parameters = false;
                }
                CandidateAdmission::Deferred {
                    reason,
                    minimum,
                    descriptor,
                } => {
                    plan.request_descriptor = Some(descriptor);
                    plan.defer_reason = Some(reason);
                    plan.minimum_required = minimum;
                }
            }
        }
        if !matches!(plan.action, CandidateAction::Install(_)) {
            if let Some(candidate) = &self.stream.candidate {
                let progress = plan.progress.expect("候选快照固定");
                if !candidate_matches && plan.candidate_complete {
                    plan.action = CandidateAction::Retire;
                    plan.retry_candidate_parameters = false;
                } else if let Some(scratch) = &candidate.current.scratch {
                    plan.batch = batch::select(BatchInputs {
                        progress,
                        replay: inputs.environment_replay,
                        recipes: &scratch.plan,
                        source_extent: candidate.current.version.layout.source_extent,
                        max_chunk_bytes: inputs.max_chunk_bytes,
                        limits: &self.capabilities.limits,
                        quota: BoundedQuota::default(),
                        has_renderable_views: true,
                    })?;
                }
            }
        }
        self.finish_bounded_plan(plan, capacity)
    }
}
