//! Glass之后、Skin/AO之前插入Charlie；重建必须保留全部已准入域。
use super::*;
use crate::production::frame_graph::{self as fg, CompiledProductionGraph, ProductionGraphError};
use std::sync::Arc;
impl CompiledProductionGraph {
    pub(crate) fn sheen_layout(&self) -> &Arc<SheenGraphLayout> {
        &self.sheen
    }
    pub(crate) fn with_sheen_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<SheenGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        super::validation::validate(&layout)?;
        let (g, m) = fg::assembly::scene::build_with_local_light_directory_resources(
            config,
            self.environment,
            self.environment_batch.as_ref(),
            self.occlusion,
            self.mesh_lod,
            &self.geometry_pages,
            &self.shadow_families,
            &self.materials,
            &self.shadow_casters,
            &self.shadow_csm,
            &self.draw_count,
            &self.auxiliary_outputs,
            &self.temporal,
            &self.temporal_color,
            self.temporal_color_sources,
            &self.local_light_directory,
        );
        let (g, m) = fg::glass::extend_skin_base(g, m, &self.glass, self.glass_sources)?;
        let (g, m) = super::access::extend(g, m, &layout)?;
        self.passes = g
            .topological_sort()
            .map_err(|e| ProductionGraphError::InvalidGraph(e.to_string()))?
            .into_iter()
            .map(|id| {
                m.iter()
                    .find_map(|(p, k)| (*p == id).then_some(*k))
                    .ok_or(ProductionGraphError::UnknownPass(id))
            })
            .collect::<Result<_, _>>()?;
        self.sheen = layout;
        Ok(self)
    }
}
