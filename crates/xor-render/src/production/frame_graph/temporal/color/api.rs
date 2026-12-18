//! 同版已准入颜色票据最后联合入图；无TAA明确清空旧目录。
use super::*;
use crate::production::frame_graph::{self as fg, CompiledProductionGraph, ProductionGraphError};
use std::sync::Arc;

impl TemporalColorGraphLayout {
    /// 所有参数来自预先准入的配对owner，固定顺序color/depth/id/reactive；旧Reactive与颜色共同提交。
    pub fn new(
        active_view_mask: u32,
        input: [TemporalColorGraphTexture; 4],
        candidate: [TemporalColorGraphTexture; 4],
        uniform: TemporalGraphBuffer,
    ) -> Result<Self, ProductionGraphError> {
        super::validation::validate(active_view_mask, &input, &candidate, uniform)?;
        Ok(Self {
            clouds: false,
            active_view_mask,
            input: Some(input),
            candidate: Some(candidate),
            uniform: Some(uniform),
        })
    }
    /// 实际颜色历史存在，不以作者配置推断GPU执行。
    pub fn enabled(&self) -> bool {
        self.input.is_some()
    }
    /// 本帧真实TAA视图集合；混合视图其余区域由同一Pass直通当前HDR。
    pub fn active_view_mask(&self) -> u32 {
        self.active_view_mask
    }
    /// Prelude写入的私有late inputs，不是encode时猜测的旧快照来源。
    pub fn inputs(&self) -> &[TemporalColorGraphTexture] {
        self.input.as_ref().map_or(&[], |v| v.as_slice())
    }
    /// 提交后可成为下一帧baseline的不可变候选。
    pub fn candidates(&self) -> &[TemporalColorGraphTexture] {
        self.candidate.as_ref().map_or(&[], |v| v.as_slice())
    }
    /// 逐view实际256B参数，stride/容量由原Device限额和owner确定。
    pub fn uniform(&self) -> Option<TemporalGraphBuffer> {
        self.uniform
    }
}
impl CompiledProductionGraph {
    /// 最后联合扩展颜色资源，保留Motion/LOD/Count/CSM/材质及真实辅助附件访问。
    pub fn with_temporal_color_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<TemporalColorGraphLayout>,
        sources: Option<TemporalColorGraphSources>,
    ) -> Result<Self, ProductionGraphError> {
        if config.temporal_aa == crate::production::TemporalAaMode::TaaSsil
            && self
                .auxiliary_outputs
                .views()
                .iter()
                .any(|v| v.predicted_previous_depth.is_some() && v.normal_roughness.is_none())
        {
            return Err(ProductionGraphError::InvalidGraph(
                "屏幕空间间接光需要每个时序视图的法线和粗糙度".into(),
            ));
        }
        if layout.enabled() && config.temporal_aa == crate::production::TemporalAaMode::Disabled {
            return Err(ProductionGraphError::InvalidGraph(
                "关闭TAA的配置不能导入有效颜色history".into(),
            ));
        }
        fg::lod::validate(config, self.occlusion, self.mesh_lod)?;
        self.draw_count.validate(config, self.mesh_lod)?;
        if self.scene_msaa != config.scene_msaa {
            return Err(ProductionGraphError::InvalidGraph(
                "TAA扩展不得改变已准入主图采样配置".into(),
            ));
        }
        super::validation::validate_frame(
            &layout,
            sources,
            &self.auxiliary_outputs,
            &self.temporal,
            config.scene_msaa.sample_count(),
        )?;
        let (graph, mapped) = fg::assembly::scene::build_with_temporal_color_resources(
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
            &layout,
            sources,
        );
        fg::auxiliary::validate_postconditions(&graph, &mapped, &self.auxiliary_outputs)?;
        fg::temporal::access::validate_postconditions(&graph, &mapped, &self.temporal)?;
        super::access::validate_postconditions(&graph, &mapped, &layout, sources)?;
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
        self.temporal_color = layout;
        self.temporal_color_sources = sources;
        Ok(self)
    }
    /// 目录只描述身份；后端缓存另持所有相同票据，不以Arc目录充当GPU owner。
    pub fn temporal_color_layout(&self) -> &Arc<TemporalColorGraphLayout> {
        &self.temporal_color
    }
    /// 同版当帧附件身份，稳定比较不扫描资产或重建目录。
    pub fn temporal_color_sources(&self) -> Option<TemporalColorGraphSources> {
        self.temporal_color_sources
    }
}
