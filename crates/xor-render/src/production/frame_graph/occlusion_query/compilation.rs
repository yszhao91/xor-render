//! M2在全部其它资源域之后重建，保Skin/AO/LocalShadow/时域同一次准入。
use crate::production::frame_graph::{self as fg, CompiledProductionGraph, ProductionGraphError};
impl CompiledProductionGraph {
    pub(in crate::production::frame_graph) fn rebuild_before_occlusion_query(
        &self,
        config: crate::production::ProductionRendererConfig,
    ) -> Result<(crate::RenderGraph, Vec<(crate::PassId, fg::ProductionPass)>), ProductionGraphError>
    {
        let (g, m) = fg::assembly::scene::build_with_scene_post_resources(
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
            &self.scene_post,
        );
        let (g, m) = fg::glass::extend_for_screen_ao(g, m, &self.glass, self.glass_sources)?;
        let (g, m) = fg::sheen::extend(g, m, &self.sheen)?;
        let (g, m) = fg::skinning::extend_for_screen_ao(g, m, &self.skinning)?;
        let (g, m) = fg::screen_ao::extend_for_local_shadows(
            g,
            m,
            &self.screen_ao,
            &self.auxiliary_outputs,
        )?;
        let (g, m) = fg::local_shadows::extend_for_texture_streaming(
            g,
            m,
            &self.local_shadows,
            &self.materials,
        )?;
        let (g, m) = fg::texture_streaming::extend_for_occlusion_query(
            g,
            m,
            &self.texture_streaming,
            &self.materials,
        )?;
        let (g, m) = fg::scene_inputs::extend(g, m, self.wind, self.cloud_volume, self.shelter)?;
        fg::terrain::extend(g, m, &self.terrain)
    }
}
