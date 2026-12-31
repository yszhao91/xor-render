//! 唯一末尾联合扩展；保全所有旧LOD/Count/材质/环境/玻璃/Temporal依赖。
use super::*;
use crate::production::frame_graph::{self as fg, CompiledProductionGraph, ProductionGraphError};
use std::sync::Arc;
impl ScreenAoGraphLayout {
    /// 参数来自同次准入actual lease；不接受未知source或虚构allocation。
    pub fn new(
        extent: [u32; 2],
        views: Vec<ScreenAoGraphView>,
        raw: fg::AuxiliaryGraphTexture,
        filtered: fg::AuxiliaryGraphTexture,
        uniform: ScreenAoGraphUniform,
        auxiliary: &fg::AuxiliaryGraphLayout,
    ) -> Result<Self, ProductionGraphError> {
        let out = Self {
            extent,
            views,
            raw: Some(raw),
            filtered: Some(filtered),
            uniform: Some(uniform),
        };
        super::validation::validate(&out, auxiliary)?;
        Ok(out)
    }
    pub fn enabled(&self) -> bool {
        !self.views.is_empty()
    }
    pub fn views(&self) -> &[ScreenAoGraphView] {
        &self.views
    }
    pub fn raw(&self) -> Option<fg::AuxiliaryGraphTexture> {
        self.raw
    }
    pub fn filtered(&self) -> Option<fg::AuxiliaryGraphTexture> {
        self.filtered
    }
    pub fn uniform(&self) -> Option<ScreenAoGraphUniform> {
        self.uniform
    }
}
impl CompiledProductionGraph {
    /// 最后调用；不能由AO扩展丢弃玻璃或已有时域资源目录。
    pub fn with_screen_ao_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<ScreenAoGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        fg::lod::validate(config, self.occlusion, self.mesh_lod)?;
        self.draw_count.validate(config, self.mesh_lod)?;
        if self.scene_msaa != config.scene_msaa {
            return Err(ProductionGraphError::InvalidGraph(
                "SSAO扩展不能改变已准入主图采样配置".into(),
            ));
        }
        config
            .screen_ao_settings
            .validate()
            .map_err(|e| ProductionGraphError::InvalidGraph(e.into()))?;
        if config.screen_ao == crate::production::ScreenAoMode::Disabled && layout.enabled() {
            return Err(ProductionGraphError::InvalidGraph(
                "关闭SSAO不能导入AO资源".into(),
            ));
        }
        super::validation::validate(&layout, &self.auxiliary_outputs)?;
        if !layout.enabled() && !self.screen_ao.enabled() {
            return Ok(self);
        }
        self.screen_ao = layout;
        self.recompile(config)
    }
    pub fn screen_ao_layout(&self) -> &Arc<ScreenAoGraphLayout> {
        &self.screen_ao
    }
}
