//! 纯入口只区分空帧/旧采样/Bounded；具体HDR与准入按职责分叶。
use super::super::{
    layout::capacity_overflow,
    plan::{EnvironmentFramePlan, EnvironmentPlanInputs, EnvironmentPlanningBase, PlanAction},
    state::EnvironmentState,
    tickets::BankTickets,
};
use super::{
    parameters::ParameterPlan,
    plan::{BoundedFramePlan, CandidateAction},
};
use crate::{
    canvas_scene::{CanvasSceneEnvironment, EnvironmentMode},
    canvas_wgpu::CanvasRenderError,
    production::EnvironmentParameters,
};

pub(super) fn parameters(
    input: &CanvasSceneEnvironment,
    mode: EnvironmentMode,
) -> Result<EnvironmentParameters, CanvasRenderError> {
    if input.mode == mode {
        return EnvironmentParameters::new(input, 8.0).map_err(|error| {
            CanvasRenderError::InvalidEnvironment {
                reason: error.reason(),
            }
        });
    }
    let mut visible = input.clone();
    visible.mode = mode;
    EnvironmentParameters::new(&visible, 8.0).map_err(|error| {
        CanvasRenderError::InvalidEnvironment {
            reason: error.reason(),
        }
    })
}

impl EnvironmentState {
    pub(in crate::canvas_wgpu::scene::environment) fn plan_bounded(
        &self,
        inputs: EnvironmentPlanInputs<'_>,
    ) -> Result<EnvironmentFramePlan, CanvasRenderError> {
        if inputs.environment_replay.source_bytes > super::types::SOURCE_COPY_QUOTA {
            return Err(CanvasRenderError::InvalidEnvironment {
                reason: "ENV全部源重放超过固定8MiB，不得新增Copy或动态切换策略",
            });
        }
        if let Some(idle) = self.plan_bounded_idle(&inputs)? {
            return Ok(idle);
        }
        let rebuild = inputs.base == EnvironmentPlanningBase::AuthoritativeRebuild
            || self.authoritative_rebuild_required();
        let old_parameters = self
            .hdr
            .as_ref()
            .map(|hdr| hdr.parameters)
            .or_else(|| self.bank.as_ref().map(|bank| bank.parameters))
            .unwrap_or_else(|| {
                EnvironmentParameters::new(&CanvasSceneEnvironment::default(), 8.0)
                    .expect("默认环境参数合法")
            });
        // 完成回调只能推进下一份计划；同帧不能因第二次读取而将matching候选误退役。
        let progress = self
            .stream
            .candidate
            .as_ref()
            .map(|candidate| candidate.progress());
        let candidate_complete = self.stream.candidate.as_ref().is_some_and(|candidate| {
            candidate.complete(
                progress.expect("候选有进度"),
                candidate.parameter_receipt.is_completed(),
            )
        });
        let retry_candidate_parameters = self
            .stream
            .candidate
            .as_ref()
            .is_some_and(|candidate| candidate.parameter_receipt.is_cancelled_or_idle());
        let mut plan = BoundedFramePlan {
            has_views: inputs.has_renderable_views,
            rebuild,
            action: CandidateAction::Keep,
            parameters: ParameterPlan {
                parameters: old_parameters,
                lease: None,
            },
            bank: None,
            mode: self.mode,
            batch: None,
            progress,
            candidate_complete,
            desired: self.stream.desired.clone(),
            defer_reason: None,
            minimum_required: 0,
            replay: inputs.environment_replay,
            batch_id: 0,
            max_chunk_bytes: inputs.max_chunk_bytes,
            rows: None,
            access: None,
            retry_candidate_parameters,
            request_descriptor: None,
        };
        if !inputs.has_renderable_views {
            // 空帧只接收已有重放完成事实，不为被取消参数新预留暂存。
            plan.retry_candidate_parameters = false;
            return self.finish_bounded_plan(plan, 0);
        }
        if self.stream.device_epoch == 0 {
            return Err(capacity_overflow());
        }
        if inputs.input.mode == EnvironmentMode::HdrIbl {
            return self.plan_bounded_hdr(inputs, plan, old_parameters);
        }
        let wanted = parameters(inputs.input, inputs.input.mode)?;
        if !self.capabilities.sampling_supported {
            return Ok(EnvironmentFramePlan::simple(
                PlanAction::Legacy {
                    mode: inputs.input.mode,
                },
                0,
                0,
            ));
        }
        let (bank, _, bytes) = BankTickets::plan(&self.budget, self.bank.is_none(), false)?;
        plan.bank = bank;
        plan.parameters = if self.bank.is_none() {
            ParameterPlan {
                parameters: wanted,
                lease: None,
            }
        } else {
            ParameterPlan::new(
                &self.budget,
                old_parameters,
                wanted,
                rebuild
                    || self.hdr.is_some()
                    || self
                        .stream
                        .active_parameter_receipt
                        .as_ref()
                        .is_some_and(|receipt| receipt.is_cancelled_or_idle()),
            )?
        };
        plan.mode = inputs.input.mode;
        plan.desired = None;
        plan.action = CandidateAction::Retire;
        plan.retry_candidate_parameters = false;
        self.finish_bounded_plan(plan, bytes)
    }
}
