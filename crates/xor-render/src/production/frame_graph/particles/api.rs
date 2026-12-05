//! 最后扩展完整已获准图；原Shadow/Skin/HLOD/GI/Probe/TAA依赖全部保留。
use super::*;
#[cfg(feature = "wgpu-backend")]
use crate::production::frame_graph::{self as fg, CompiledProductionGraph};
#[cfg(feature = "wgpu-backend")]
impl CompiledProductionGraph {
    pub(crate) fn particle_layout(&self) -> &Arc<ParticleGraphLayout> {
        &self.particles
    }
    pub(crate) fn with_particle_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<ParticleGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        let (g, m) = self.rebuild_before_occlusion_query(config)?;
        let (g, m) = fg::occlusion_query::extend_for_spatial_coarse(g, m, &self.occlusion_queries)?;
        let (g, m) = fg::spatial_coarse::extend_for_reflection_probes(g, m, &self.spatial_coarse)?;
        let (g, m) = fg::hlod::extend_existing(g, m, &self.hlod)?;
        let (g, m) = fg::reflection_probes::extend_existing(g, m, &self.reflection_probes)?;
        let (g, m) = fg::lightmaps::access::extend(g, m, &self.lightmaps)?;
        let (g, m) = super::access::extend(g, m, &layout, &self.auxiliary_outputs)?;
        self.passes = g
            .topological_sort()
            .map_err(|e| ProductionGraphError::InvalidGraph(e.to_string()))?
            .into_iter()
            .map(|id| {
                m.iter()
                    .find_map(|(i, k)| (*i == id).then_some(*k))
                    .ok_or(ProductionGraphError::UnknownPass(id))
            })
            .collect::<Result<_, _>>()?;
        self.particles = layout;
        Ok(self)
    }
}
pub(in crate::production::frame_graph) fn extend_existing(
    g: crate::RenderGraph,
    m: Vec<(crate::PassId, super::super::ProductionPass)>,
    layout: &ParticleGraphLayout,
    auxiliary: &super::super::AuxiliaryGraphLayout,
) -> Result<
    (
        crate::RenderGraph,
        Vec<(crate::PassId, super::super::ProductionPass)>,
    ),
    ProductionGraphError,
> {
    super::access::extend(g, m, layout, auxiliary)
}
