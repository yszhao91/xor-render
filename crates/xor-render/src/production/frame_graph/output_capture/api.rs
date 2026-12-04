use super::{OutputCaptureGraph, OutputCaptureGraphLayout};
use crate::production::frame_graph::{self as fg, CompiledProductionGraph, ProductionGraphError};
impl CompiledProductionGraph {
    /// 最后派生同帧捕获图；保HLOD/Probe/AST/M2等每一实际资源域。
    pub fn with_output_capture_resources(
        &self,
        config: crate::production::ProductionRendererConfig,
        layout: OutputCaptureGraphLayout,
    ) -> Result<OutputCaptureGraph, ProductionGraphError> {
        let (g, m) = self.rebuild_before_occlusion_query(config)?;
        let (g, m) = fg::occlusion_query::extend_for_spatial_coarse(g, m, &self.occlusion_queries)?;
        let (g, m) = fg::spatial_coarse::extend_for_hlod(g, m, &self.spatial_coarse)?;
        let (g, m) = fg::hlod::extend_existing(g, m, &self.hlod)?;
        let (g, m) = fg::reflection_probes::extend_existing(g, m, &self.reflection_probes)?;
        // 捕获最后接在当前真实GI上传和采样之后，不能重建时遗漏其资源依赖。
        let (g, m) = fg::lightmaps::access::extend(g, m, &self.lightmaps)?;
        let (g, m) =
            fg::particles::extend_existing(g, m, &self.particles, &self.auxiliary_outputs)?;
        let (graph, m) = super::access::extend(g, m, self, &layout)?;
        let passes = graph
            .topological_sort()
            .map_err(|e| ProductionGraphError::InvalidGraph(e.to_string()))?
            .into_iter()
            .map(|id| {
                m.iter()
                    .find_map(|(p, k)| (*p == id).then_some(*k))
                    .ok_or(ProductionGraphError::UnknownPass(id))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(OutputCaptureGraph {
            graph,
            passes,
            layout,
        })
    }
}
