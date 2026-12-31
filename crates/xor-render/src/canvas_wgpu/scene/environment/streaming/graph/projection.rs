//! 从同一获准动作推导future active/COW/batch；不能借提交后的状态再编译。
use super::super::{
    plan::{BoundedFramePlan, CandidateAction},
    types::BatchRange,
};
use super::{EnvironmentState, access};
use crate::{
    canvas_scene::EnvironmentMode,
    canvas_wgpu::CanvasRenderError,
    production::{EnvironmentBatchGraphPlan, EnvironmentBatchScope},
};

fn invalid() -> CanvasRenderError {
    CanvasRenderError::InvalidEnvironment {
        reason: "获准环境纯计划缺少未来版本/参数或批次事实",
    }
}

impl EnvironmentState {
    pub(in crate::canvas_wgpu::scene::environment) fn planned_bounded_graph(
        &self,
        plan: Option<&BoundedFramePlan>,
        probe_packet_allocation_id: Option<u64>,
    ) -> Result<EnvironmentBatchGraphPlan, CanvasRenderError> {
        let mut active = self.hdr.as_ref().map(|value| &value.version);
        if let Some(plan) = plan {
            match &plan.action {
                CandidateAction::Promote => {
                    active = Some(
                        &self
                            .stream
                            .candidate
                            .as_ref()
                            .ok_or_else(invalid)?
                            .current
                            .version,
                    );
                }
                CandidateAction::Retire if plan.mode != EnvironmentMode::HdrIbl => active = None,
                _ => {}
            }
        }
        let mut parameters_id = active
            .map(|version| version.params.lease.id())
            .or_else(|| self.bank.as_ref().map(|bank| bank.params.lease.id()));
        if let Some(plan) = plan {
            if active.is_none() {
                parameters_id = plan
                    .bank
                    .as_ref()
                    .map(|tickets| tickets.params.id())
                    .or_else(|| match &plan.action {
                        CandidateAction::Install(new) => {
                            new.tickets.bank.as_ref().map(|tickets| tickets.params.id())
                        }
                        _ => None,
                    })
                    .or(parameters_id);
            }
            if let Some(lease) = &plan.parameters.lease {
                parameters_id = Some(lease.id());
            }
        }
        let mut graph = EnvironmentBatchGraphPlan {
            device_epoch: self.stream.device_epoch,
            active_version_id: active.map_or(0, |version| version.version_id),
            // Probe提交在全局环境提交之后，包的64B前缀即为最终全局绑定。
            active_parameters_allocation_id: probe_packet_allocation_id.or(parameters_id),
            candidate_generation: 0,
            batch_id: 0,
            scope: EnvironmentBatchScope::Idle,
            accesses: Vec::new(),
        };
        if let Some(plan) = plan {
            if let Some(batch) = &plan.batch {
                graph.candidate_generation = match &plan.action {
                    CandidateAction::Install(new) => new.version_id,
                    CandidateAction::Keep => {
                        self.stream
                            .candidate
                            .as_ref()
                            .ok_or_else(invalid)?
                            .current
                            .version
                            .version_id
                    }
                    _ => return Err(invalid()),
                };
                graph.batch_id = plan.batch_id;
                graph.scope = match batch.range {
                    BatchRange::SourceRows { .. } => EnvironmentBatchScope::SourceCopy,
                    BatchRange::Recipes { .. } => EnvironmentBatchScope::Cook,
                };
                graph.accesses = plan
                    .access
                    .as_ref()
                    .ok_or_else(invalid)?
                    .accesses
                    .iter()
                    .map(access)
                    .collect();
            } else if plan.access.is_some() {
                return Err(invalid());
            }
        }
        if graph.device_epoch == 0 || graph.active_parameters_allocation_id.is_none() {
            return Err(invalid());
        }
        Ok(graph)
    }
}
