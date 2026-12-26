//! 末尾联合扩展全部既有生产目录；无motion计划明确清空Temporal缓存。
use super::*;
use crate::production::frame_graph::{CompiledProductionGraph, ProductionGraphError};
use std::sync::Arc;

impl TemporalGraphLayout {
    /// 使用准入后实际分配票据构造目录；不创建GPU资源。
    pub fn new(
        storage: bool,
        active_view_mask: u32,
        owned: [TemporalGraphBuffer; 3],
        capture_params: Option<TemporalGraphBuffer>,
    ) -> Result<Self, ProductionGraphError> {
        super::validation::validate(storage, active_view_mask, &owned, capture_params)?;
        Ok(Self {
            storage,
            active_view_mask,
            owned: Some(owned),
            capture_params,
        })
    }
    /// 当前存在实际motion消费者与一次候选捕获。
    pub fn enabled(&self) -> bool {
        self.owned.is_some()
    }
    /// 当前实例路线；Attributes捕获通过Copy，不伪造Compute参数。
    pub fn storage(&self) -> bool {
        self.storage
    }
    /// 所有显式motion有效视图的槽位集合。
    pub fn active_view_mask(&self) -> u32 {
        self.active_view_mask
    }
    /// 固定顺序candidate/input/view_uniform的完整实际容量。
    pub fn buffers(&self) -> &[TemporalGraphBuffer] {
        self.owned.as_ref().map_or(&[], |owned| owned.as_slice())
    }
    /// Storage路线的实际16B捕获参数；Attributes不创建此Buffer。
    pub fn capture_params(&self) -> Option<TemporalGraphBuffer> {
        self.capture_params
    }
}

impl CompiledProductionGraph {
    /// 同帧同时更新运动与颜色时，直接构造二者联合图。颜色扩展已经校验主图、
    /// 视图附件、运动读写和颜色后置条件，不再先排序一张立即丢弃的运动图。
    #[cfg(feature = "wgpu-backend")]
    pub(crate) fn with_temporal_frame(
        mut self,
        config: crate::production::ProductionRendererConfig,
        motion: Arc<TemporalGraphLayout>,
        color: Arc<TemporalColorGraphLayout>,
        sources: Option<TemporalColorGraphSources>,
    ) -> Result<Self, ProductionGraphError> {
        super::access::validate_views(&motion, &self.auxiliary_outputs)?;
        self.temporal = motion;
        self.with_temporal_color_resources(config, color, sources)
    }

    /// 必须最后扩展；保留LOD、Count、CSM、材质与辅助附件的真实访问。
    pub fn with_temporal_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<TemporalGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        super::super::lod::validate(config, self.occlusion, self.mesh_lod)?;
        self.draw_count.validate(config, self.mesh_lod)?;
        if self.scene_msaa != config.scene_msaa {
            return Err(ProductionGraphError::InvalidGraph(
                "Temporal扩展不能改变主图采样配置".into(),
            ));
        }
        super::access::validate_views(&layout, &self.auxiliary_outputs)?;
        let (graph, mapped) = super::super::assembly::scene::build_with_temporal_resources(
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
            &layout,
        );
        super::super::auxiliary::validate_postconditions(&graph, &mapped, &self.auxiliary_outputs)?;
        super::access::validate_postconditions(&graph, &mapped, &layout)?;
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
            .collect::<Result<Vec<_>, _>>()?;
        self.temporal = layout;
        self.temporal_color = Arc::default();
        self.temporal_color_sources = None;
        Ok(self)
    }
    /// 目录只描述身份，缓存必须另持与这些身份配对的原lease。
    pub fn temporal_layout(&self) -> &Arc<TemporalGraphLayout> {
        &self.temporal
    }
}
