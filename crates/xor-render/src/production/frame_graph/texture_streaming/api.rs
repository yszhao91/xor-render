//! 全域末尾扩展，保留玻璃、Sheen、蒙皮、AO与局部影的真实访问。
use super::*;
use crate::production::frame_graph::{self as fg, CompiledProductionGraph};
impl CompiledProductionGraph {
    pub fn texture_streaming_layout(&self) -> &Arc<TextureStreamingGraphLayout> {
        &self.texture_streaming
    }
    pub fn with_texture_streaming_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<TextureStreamingGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        if self.scene_msaa != config.scene_msaa {
            return Err(ProductionGraphError::InvalidGraph(
                "流送Copy不能改变已获准主图采样配置".into(),
            ));
        }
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
        let (g, m) = super::access::extend(g, m, &layout, &self.materials)?;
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
        self.texture_streaming = layout;
        Ok(self)
    }
}
