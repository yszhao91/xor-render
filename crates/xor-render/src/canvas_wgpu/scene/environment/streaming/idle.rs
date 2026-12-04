//! Ready只免除重复装配；权威重建、源/标量变化和未完成Copy仍走原完整事务。
use super::super::{
    plan::{EnvironmentFramePlan, EnvironmentPlanInputs, EnvironmentPlanningBase, PlanAction},
    state::EnvironmentState,
};
use crate::{canvas_scene::EnvironmentMode, canvas_wgpu::CanvasRenderError};

impl EnvironmentState {
    pub(super) fn plan_bounded_idle(
        &self,
        inputs: &EnvironmentPlanInputs<'_>,
    ) -> Result<Option<EnvironmentFramePlan>, CanvasRenderError> {
        if !inputs.has_renderable_views
            || inputs.input.mode != EnvironmentMode::HdrIbl
            || self.mode != EnvironmentMode::HdrIbl
            || inputs.base != EnvironmentPlanningBase::Current
            || self.authoritative_rebuild_required()
            || self.stream.candidate.is_some()
            || self.stream.defer_reason.is_some()
            || self.bank.is_none()
            || self
                .stream
                .active_parameter_receipt
                .as_ref()
                .is_some_and(|r| !r.is_completed())
        {
            return Ok(None);
        }
        let Some(active) = &self.hdr else {
            return Ok(None);
        };
        if !active.version.completion.is_ready()
            || !active.version.dfg.completion.is_ready()
            || self.stream.desired.as_ref() != Some(&active.version.source)
        {
            return Ok(None);
        }
        self.capabilities.require_cook()?;
        // 保持缺源/重复key/同修订内容碰撞原拒绝；这里只比较不可变标量身份。
        let asset = self.selected_asset(inputs)?;
        if !active.version.source.matches(asset)
            || active.parameters
                != super::planning::parameters(inputs.input, EnvironmentMode::HdrIbl)?
        {
            return Ok(None);
        }
        Ok(Some(EnvironmentFramePlan::simple(
            PlanAction::BoundedIdle {
                replay: inputs.environment_replay,
            },
            0,
            0,
        )))
    }
}
