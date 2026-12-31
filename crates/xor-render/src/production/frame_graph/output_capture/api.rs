use super::{OutputCaptureGraph, OutputCaptureGraphLayout};
use crate::production::frame_graph::{CompiledProductionGraph, ProductionGraphError};
impl CompiledProductionGraph {
    /// 最后派生同帧捕获图；保HLOD/Probe/AST/M2等每一实际资源域。
    pub fn with_output_capture_resources(
        &self,
        config: crate::production::ProductionRendererConfig,
        layout: OutputCaptureGraphLayout,
    ) -> Result<OutputCaptureGraph, ProductionGraphError> {
        let (g, m) = self.rebuild_resources(config)?;
        let (graph, m) = super::access::extend(g, m, self, &layout)?;
        let passes = super::super::compilation::ordered_passes(&graph, &m)?;
        Ok(OutputCaptureGraph {
            graph,
            passes,
            layout,
        })
    }
}
