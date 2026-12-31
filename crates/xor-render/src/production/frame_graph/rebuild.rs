//! 普通帧、恢复帧及捕获按同一顺序重放本次已准入的全部资源目录。
use crate::production::frame_graph::{
    self as fg, CompiledProductionGraph, ProductionGraphError, ProductionPass,
    ProductionRendererConfig,
};
use crate::{PassId, RenderGraph};

impl CompiledProductionGraph {
    /// 在私有候选上完成全部依赖校验后才替换执行序列。目录相等时后续计划会跳过重接。
    pub(super) fn recompile(
        mut self,
        config: ProductionRendererConfig,
    ) -> Result<Self, ProductionGraphError> {
        let (graph, mapped) = self.rebuild_resources(config)?;
        self.passes = fg::compilation::ordered_passes(&graph, &mapped)?;
        Ok(self)
    }

    pub(super) fn rebuild_resources(
        &self,
        config: ProductionRendererConfig,
    ) -> Result<(RenderGraph, Vec<(PassId, ProductionPass)>), ProductionGraphError> {
        if self.scene_msaa != config.scene_msaa {
            return Err(ProductionGraphError::InvalidGraph(
                "资源重建不能改变已准入主图采样配置".into(),
            ));
        }
        if self.final_resources.scene_post.enabled()
            && !self
                .auxiliary_outputs
                .accesses()
                .iter()
                .any(|a| a.role == fg::AuxiliaryGraphRole::Depth)
        {
            return Err(ProductionGraphError::InvalidGraph(
                "ScenePost缺真实解析深度producer".into(),
            ));
        }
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
            &self.final_resources.scene_post,
        );
        let (g, m) = fg::glass::extend(g, m, &self.glass, self.glass_sources)?;
        let (g, m) = fg::sheen::extend(g, m, &self.sheen)?;
        let (g, m) = fg::skinning::extend(g, m, &self.skinning)?;
        let (g, m) = fg::screen_ao::extend(g, m, &self.screen_ao, &self.auxiliary_outputs)?;
        let (g, m) = fg::local_shadows::extend(g, m, &self.local_shadows, &self.materials)?;
        let (g, m) = fg::texture_streaming::extend(
            g,
            m,
            &self.final_resources.texture_streaming,
            &self.materials,
        )?;
        let (g, m) = fg::scene_inputs::extend(
            g,
            m,
            self.final_resources.wind,
            self.final_resources.cloud_volume,
            self.final_resources.shelter,
        )?;
        let (g, m) = fg::terrain::extend(g, m, &self.terrain)?;
        let (g, m) = fg::occlusion_query::extend(g, m, &self.occlusion_queries)?;
        let (g, m) = fg::spatial_coarse::extend(g, m, &self.spatial_coarse)?;
        let (g, m) = fg::hlod::extend_existing(g, m, &self.final_resources.hlod)?;
        let (g, m) =
            fg::reflection_probes::extend_existing(g, m, &self.final_resources.reflection_probes)?;
        let (g, m) = fg::lightmaps::extend_existing(g, m, &self.final_resources.lightmaps)?;
        let (g, m) = fg::particles::extend(
            g,
            m,
            &self.final_resources.particles,
            &self.auxiliary_outputs,
        )?;
        fg::auxiliary::validate_postconditions(&g, &m, &self.auxiliary_outputs)?;
        fg::temporal::access::validate_postconditions(&g, &m, &self.temporal)?;
        fg::temporal::color::access::validate_postconditions(
            &g,
            &m,
            &self.temporal_color,
            self.temporal_color_sources,
        )?;
        Ok((g, m))
    }
}
