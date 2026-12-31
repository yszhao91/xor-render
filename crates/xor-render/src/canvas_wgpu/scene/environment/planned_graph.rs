//! 本帧未来图只来自纯plan固定事实；提交/执行不得重新读取callback改变分支。
#[cfg(test)]
mod tests;
use super::{
    capabilities::EnvironmentPipelineFlavor,
    plan::{EnvironmentFramePlan, PlanAction},
    state::EnvironmentState,
};
use crate::{
    canvas_wgpu::CanvasRenderError,
    production::{EnvironmentBatchGraphPlan, EnvironmentGraphState},
};

pub(in crate::canvas_wgpu) enum EnvironmentPlannedGraph {
    NoRender,
    Immediate(EnvironmentGraphState),
    Bounded(EnvironmentBatchGraphPlan),
}

impl EnvironmentState {
    pub(in crate::canvas_wgpu) fn planned_graph(
        &self,
        plan: &EnvironmentFramePlan,
        flavor: EnvironmentPipelineFlavor,
        probe_packet_allocation_id: Option<u64>,
    ) -> Result<EnvironmentPlannedGraph, CanvasRenderError> {
        if matches!(&plan.action, PlanAction::NoRender { .. })
            || matches!(&plan.action, PlanAction::Bounded(bounded) if !bounded.has_views)
        {
            return Ok(EnvironmentPlannedGraph::NoRender);
        }
        if flavor == EnvironmentPipelineFlavor::LegacyModes {
            return Ok(EnvironmentPlannedGraph::Immediate(
                EnvironmentGraphState::Legacy,
            ));
        }
        let state = match &plan.action {
            PlanAction::BoundedIdle { .. } => {
                return self
                    .planned_bounded_graph(None, probe_packet_allocation_id)
                    .map(EnvironmentPlannedGraph::Bounded);
            }
            PlanAction::Bounded(bounded) => {
                return self
                    .planned_bounded_graph(Some(bounded), probe_packet_allocation_id)
                    .map(EnvironmentPlannedGraph::Bounded);
            }
            PlanAction::Legacy { .. } => EnvironmentGraphState::Legacy,
            PlanAction::Fallback { .. } => EnvironmentGraphState::Fallback,
            PlanAction::ReuseHdr { scratch, .. } => {
                scratch
                    .as_ref()
                    .map_or(EnvironmentGraphState::Ready, |scratch| {
                        EnvironmentGraphState::Cook {
                            dfg_required: scratch.plan.dfg_required,
                        }
                    })
            }
            PlanAction::ReplaceHdr(new) => EnvironmentGraphState::Cook {
                dfg_required: new.recipes.dfg_required,
            },
            PlanAction::NoRender { .. } => unreachable!("空帧已在入口返回"),
        };
        Ok(EnvironmentPlannedGraph::Immediate(state))
    }
}
