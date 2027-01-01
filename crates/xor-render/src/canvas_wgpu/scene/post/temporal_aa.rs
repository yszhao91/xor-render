//! 原尺寸HDR时序Resolve；程序、按帧不可变BG与实际执行分层。
mod bindings;
mod cloud_history;
mod clouds;
mod encoding;
mod pipeline;
#[cfg(test)]
mod tests;

use super::super::ScenePipelines;
use crate::canvas_wgpu::CanvasRenderError;
use std::sync::Arc;

pub(in crate::canvas_wgpu) struct TemporalAaState {
    ssil: bool,
    program: Option<Arc<pipeline::TemporalAaProgram>>,
    bindings: Option<bindings::TemporalAaBindings>,
}
pub(in crate::canvas_wgpu) struct TemporalAaProgramStage(bool);
pub(in crate::canvas_wgpu) struct PreparedTemporalAaProgram(Arc<pipeline::TemporalAaProgram>);

impl TemporalAaState {
    pub(in crate::canvas_wgpu) fn new(config: crate::production::ProductionRendererConfig) -> Self {
        Self {
            ssil: config.temporal_aa == crate::production::TemporalAaMode::TaaSsil
                && config.debug_view == crate::production::DebugViewMode::Lit,
            program: None,
            bindings: None,
        }
    }
    pub(in crate::canvas_wgpu) fn prepared_pipeline_count(&self) -> u32 {
        4 * u32::from(self.program.is_some())
    }
    /// 仅测试读取实际BG的原owner；不构造第二份历史或扩张生产公开字段。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_color_inputs(
        &self,
    ) -> Option<&super::super::temporal::TemporalColorBindingsSnapshot> {
        self.bindings.as_ref().map(|binding| &binding.color)
    }
    /// 只有实际未来TAA需求才准备时序解析、云积分与两种天空合成共四个PSO；本方法没有GPU创建或业务发布。
    pub(in crate::canvas_wgpu) fn stage_programs(
        &self,
        device: &wgpu::Device,
        _pipelines: &ScenePipelines,
        enabled: bool,
    ) -> Result<Option<TemporalAaProgramStage>, CanvasRenderError> {
        if !enabled || self.program.is_some() {
            return Ok(None);
        }
        pipeline::validate(&device.limits(), self.ssil)?;
        Ok(Some(TemporalAaProgramStage(self.ssil)))
    }
    pub(in crate::canvas_wgpu) fn publish(&mut self, prepared: PreparedTemporalAaProgram) {
        self.program = Some(prepared.0);
    }
}
impl TemporalAaProgramStage {
    pub(in crate::canvas_wgpu) fn pipeline_count(&self) -> u32 {
        4
    }
    /// Root先原ProgramBudget准入，再在同Device checked scope调用，不在这里发布。
    pub(in crate::canvas_wgpu) fn prepare(
        self,
        device: &wgpu::Device,
        pipelines: &ScenePipelines,
    ) -> PreparedTemporalAaProgram {
        PreparedTemporalAaProgram(Arc::new(pipeline::create(device, self.0, pipelines)))
    }
}
