//! 作者buffer任务只提供真实Owner投影，排序和危险关系沿原RenderGraph。
mod build;
mod layout;
#[cfg(test)]
mod tests;
use super::{CompiledProductionGraph, ProductionGraphError};
pub(crate) use layout::{
    ComputeGraphBuffer, ComputeGraphCopy, ComputeGraphLayout, ComputeGraphResource,
    ComputeGraphTexture, ComputeGraphTextureCopy,
};
#[cfg_attr(
    not(any(test, feature = "wgpu-backend")),
    allow(dead_code, reason = "同一帧图编译核由GPU执行器及无设备合同测试消费")
)]
impl CompiledProductionGraph {
    pub(crate) fn compile_compute(
        layout: ComputeGraphLayout,
    ) -> Result<Self, ProductionGraphError> {
        layout.validate()?;
        let passes = build::passes(&layout)?;
        let mut graph = super::empty::graph();
        graph.passes = passes;
        graph.compute = std::sync::Arc::new(layout);
        Ok(graph)
    }
    pub(crate) fn compute_layout(&self) -> &ComputeGraphLayout {
        &self.compute
    }
}
