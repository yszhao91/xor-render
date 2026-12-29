//! 同一真实Surface输入上的有限空间AO；程序准备与资源提交保持分离。
mod bindings;
mod bridge;
mod encoding;
mod frame;
mod graph;
mod params;
mod pipeline;
#[cfg(test)]
mod tests;
mod tile;
mod uniform;
use crate::canvas_wgpu::CanvasRenderError;
pub(in crate::canvas_wgpu) use bindings::ScreenAoLightingSnapshot;
pub(in crate::canvas_wgpu) use frame::active as frame_active;
pub(in crate::canvas_wgpu) use frame::ScreenAoFramePlan;
use std::sync::Arc;

#[derive(Default)]
pub(in crate::canvas_wgpu) struct ScreenAoState {
    program: Option<Arc<pipeline::ScreenAoProgram>>,
    uniform: Option<uniform::ScreenAoUniform>,
    bindings: Option<bindings::ScreenAoBindings>,
}
pub(in crate::canvas_wgpu) struct ScreenAoProgramStage;
pub(in crate::canvas_wgpu) struct PreparedScreenAoProgram(Arc<pipeline::ScreenAoProgram>);
impl ScreenAoState {
    /// 只用真实未来需求；NoRender和暖程序不创建GPU对象。
    pub(in crate::canvas_wgpu) fn stage_programs(
        &self,
        required: bool,
    ) -> Result<Option<ScreenAoProgramStage>, CanvasRenderError> {
        Ok((required && self.program.is_none()).then_some(ScreenAoProgramStage))
    }
    pub(in crate::canvas_wgpu) fn prepared_pipeline_count(&self) -> u32 {
        self.program
            .as_ref()
            .map_or(0, |p| 2 + u32::from(p.tile.is_some()))
    }
    pub(in crate::canvas_wgpu) fn publish(&mut self, program: PreparedScreenAoProgram) {
        self.program = Some(program.0);
    }
}
impl ScreenAoProgramStage {
    pub(in crate::canvas_wgpu) fn pipeline_count(&self) -> u32 {
        2 + u32::from(tile::enabled())
    }
    /// Root统一Validation scope内准备；成功之后才允许发布。
    pub(in crate::canvas_wgpu) fn prepare(self, device: &wgpu::Device) -> PreparedScreenAoProgram {
        PreparedScreenAoProgram(Arc::new(pipeline::ScreenAoProgram::new(device)))
    }
}
