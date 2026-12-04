//! 最后扩展完整联合图；保留既有环境/LOD/Count/阴影/时域/灯目录。
use super::*;
use crate::production::frame_graph::{self as fg, CompiledProductionGraph, ProductionGraphError};
use std::sync::Arc;
impl GlassGraphLayout {
    /// 参数只能来自同帧提前获准的实际票据；Disabled必须使用Default。
    pub fn new(
        views: Vec<GlassGraphView>,
        view_uniform: GlassGraphBuffer,
        draw_uniform: GlassGraphBuffer,
        sampling: Vec<GlassGraphBuffer>,
    ) -> Result<Self, ProductionGraphError> {
        let out = Self {
            views,
            view_uniform: Some(view_uniform),
            draw_uniform: Some(draw_uniform),
            sampling,
        };
        super::validation::validate(&out)?;
        Ok(out)
    }
    pub fn enabled(&self) -> bool {
        !self.views.is_empty()
    }
    pub fn views(&self) -> &[GlassGraphView] {
        &self.views
    }
    pub fn view_uniform(&self) -> Option<GlassGraphBuffer> {
        self.view_uniform
    }
    pub fn draw_uniform(&self) -> Option<GlassGraphBuffer> {
        self.draw_uniform
    }
    pub fn sampling(&self) -> &[GlassGraphBuffer] {
        &self.sampling
    }
}
impl CompiledProductionGraph {
    /// 在所有其他扩展之后调用，原无玻璃图不会新增Pass或附件。
    pub fn with_glass_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<GlassGraphLayout>,
        sources: Option<GlassGraphSources>,
    ) -> Result<Self, ProductionGraphError> {
        super::validation::validate(&layout)?;
        super::validation::sources(&layout, sources, config.scene_msaa.sample_count())?;
        let (graph, mapped) = fg::assembly::scene::build_with_local_light_directory_resources(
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
        let (graph, mapped) = super::access::extend(graph, mapped, &layout, sources)?;
        self.passes = graph
            .topological_sort()
            .map_err(|e| ProductionGraphError::InvalidGraph(e.to_string()))?
            .into_iter()
            .map(|id| {
                mapped
                    .iter()
                    .find_map(|(p, k)| (*p == id).then_some(*k))
                    .ok_or(ProductionGraphError::UnknownPass(id))
            })
            .collect::<Result<_, _>>()?;
        self.glass = layout;
        self.glass_sources = sources;
        Ok(self)
    }
    pub fn glass_layout(&self) -> &Arc<GlassGraphLayout> {
        &self.glass
    }
    pub fn glass_sources(&self) -> Option<GlassGraphSources> {
        self.glass_sources
    }
}
