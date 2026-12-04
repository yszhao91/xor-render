//! 实际覆盖反应遮罩：排序透明/工具三角与主图真实边线，不从ID猜透明。
mod edges;
mod encoding;
mod feedback;
mod pipeline;
mod resolve;
mod surfaces;
#[cfg(test)]
mod tests;
mod tools;

use super::ScenePipelines;
use crate::canvas_wgpu::CanvasRenderError;
use std::sync::Arc;

pub(in crate::canvas_wgpu) struct TemporalReactiveState {
    program: Option<Arc<pipeline::ReactiveProgram>>,
    wind_program: Option<Arc<pipeline::ReactiveProgram>>,
    bindings: Option<resolve::ReactiveBindings>,
}
pub(in crate::canvas_wgpu) struct TemporalReactiveProgramStage {
    count: u32,
    wind: bool,
}
pub(in crate::canvas_wgpu) struct PreparedTemporalReactiveProgram(
    Arc<pipeline::ReactiveProgram>,
    bool,
);

impl TemporalReactiveState {
    pub(in crate::canvas_wgpu) fn new() -> Self {
        Self {
            program: None,
            wind_program: None,
            bindings: None,
        }
    }
    pub(in crate::canvas_wgpu) fn prepared_pipeline_count(&self) -> u32 {
        self.program.as_ref().map_or(0, |p| p.pipeline_count())
            + self.wind_program.as_ref().map_or(0, |p| p.pipeline_count())
    }
    /// 纯需求阶段；原program账本准入及真实Validation成功前不创建/发布。
    pub(in crate::canvas_wgpu) fn stage_programs(
        &self,
        device: &wgpu::Device,
        pipelines: &ScenePipelines,
        enabled: bool,
    ) -> Result<Option<TemporalReactiveProgramStage>, CanvasRenderError> {
        if !enabled || self.program.is_some() {
            return Ok(None);
        }
        let limits = device.limits();
        if limits.max_color_attachments < 1 {
            return Err(CanvasRenderError::UnsupportedTemporalAa {
                limit: "max_color_attachments",
                required: 1,
                available: 0,
            });
        }
        Ok(Some(TemporalReactiveProgramStage {
            count: pipeline::count(pipelines),
            wind: false,
        }))
    }
    pub(in crate::canvas_wgpu::scene) fn stage_wind_programs(
        &self,
        device: &wgpu::Device,
        p: &ScenePipelines,
        enabled: bool,
    ) -> Result<Option<TemporalReactiveProgramStage>, CanvasRenderError> {
        if !enabled || self.wind_program.is_some() {
            return Ok(None);
        }
        super::wind::layout::validate(&device.limits(), 2 + u32::from(p.visible.is_some()))?;
        Ok(Some(TemporalReactiveProgramStage {
            count: 6 + 6 * u32::from(p.visible.is_some()),
            wind: true,
        }))
    }
    fn program_for<'a>(
        &'a self,
        wind: bool,
        original: &'a pipeline::ReactiveProgram,
    ) -> &'a pipeline::ReactiveProgram {
        if wind {
            self.wind_program
                .as_deref()
                .expect("Wind反应覆盖须先同预算准入")
        } else {
            original
        }
    }
    pub(in crate::canvas_wgpu) fn publish(&mut self, prepared: PreparedTemporalReactiveProgram) {
        if prepared.1 {
            self.wind_program = Some(prepared.0);
        } else {
            self.program = Some(prepared.0);
        }
    }
}
impl TemporalReactiveProgramStage {
    pub(in crate::canvas_wgpu) fn pipeline_count(&self) -> u32 {
        self.count
    }
    pub(in crate::canvas_wgpu) fn prepare(
        self,
        device: &wgpu::Device,
        pipelines: &ScenePipelines,
    ) -> PreparedTemporalReactiveProgram {
        let program = if self.wind {
            pipeline::create_with_wind(device, pipelines, true)
        } else {
            pipeline::create(device, pipelines)
        };
        assert_eq!(
            program.pipeline_count(),
            self.count,
            "真实PSO数必须等于已准入需求"
        );
        PreparedTemporalReactiveProgram(Arc::new(program), self.wind)
    }
}
