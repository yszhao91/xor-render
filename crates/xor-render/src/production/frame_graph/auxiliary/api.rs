//! 公开只读目录与联合编译；冷图缓存不持GPUowner，不猜测下一帧allocation身份。
use super::*;
use crate::production::frame_graph::{CompiledProductionGraph, ProductionGraphError};
use std::sync::Arc;

impl AuxiliaryGraphLayout {
    /// 使用已获准的真实lease身份构造目录；必须早于业务提交和GPU创建。
    pub fn new(
        views: Vec<AuxiliaryGraphView>,
        source_ids: Option<AuxiliaryGraphBuffer>,
    ) -> Result<Self, ProductionGraphError> {
        let accesses = super::validation::validate(&views, source_ids)?;
        Ok(Self {
            views,
            source_ids,
            accesses,
            shared_main_depth: false,
            split_light: None,
            deferred_material: None,
        })
    }

    /// 当前实际存在辅助生产与解析阶段。
    pub fn enabled(&self) -> bool {
        !self.views.is_empty()
    }
    /// 同版有效视图资格；局部区域之外的像素不属于该视图导出。
    pub fn views(&self) -> &[AuxiliaryGraphView] {
        &self.views
    }
    /// 可选的真实源对象token读取目录。
    pub fn source_ids(&self) -> Option<AuxiliaryGraphBuffer> {
        self.source_ids
    }
    /// 按allocation去重的clear/store/sample/write访问合同。
    pub fn accesses(&self) -> &[AuxiliaryGraphAccess] {
        &self.accesses
    }
    /// 与相机、真实producer和解析程序一致的固定Reverse约定。
    pub fn depth_convention(&self) -> AuxiliaryDepthConvention {
        AuxiliaryDepthConvention::ReverseZeroToOne
    }
    /// 多采样和单采样均执行同一显式最近样本解析规则。
    pub fn resolve_policy(&self) -> AuxiliaryResolvePolicy {
        AuxiliaryResolvePolicy::NearestReverseDepthLowestSample
    }
}

impl CompiledProductionGraph {
    /// 最后扩展已联合准入的图；复用实际LOD／Count／材质／几何资源访问。
    pub fn with_auxiliary_outputs(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<AuxiliaryGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        // 扩展不得让不匹配的config绕过原LOD／Count依赖或改变已准入采样合同。
        super::super::lod::validate(config, self.occlusion, self.mesh_lod)?;
        self.draw_count.validate(config, self.mesh_lod)?;
        if self.scene_msaa != config.scene_msaa {
            return Err(ProductionGraphError::InvalidGraph(
                "辅助扩展不能改变已准入主图采样配置".into(),
            ));
        }
        if layout.enabled()
            && layout
                .views()
                .iter()
                .any(|v| v.source_sample_count != config.scene_msaa.sample_count())
        {
            return Err(ProductionGraphError::InvalidGraph(
                "辅助源采样数必须与获准主图配置一致".into(),
            ));
        }
        let (graph, mapped) = super::super::assembly::scene::build_with_auxiliary_resources(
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
            &layout,
        );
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
        self.auxiliary_outputs = layout;
        // Temporal属于最后一次联合扩展，替换附件后须由同版计划重新接入。
        self.temporal = Arc::default();
        self.temporal_color = Arc::default();
        self.temporal_color_sources = None;
        Ok(self)
    }

    /// 图缓存比较完整实际附件目录，不能只比较请求位或viewport数量。
    pub fn auxiliary_outputs_layout(&self) -> &Arc<AuxiliaryGraphLayout> {
        &self.auxiliary_outputs
    }
    /// 后端消费者检查同版附件clear/store/采样与解析资格。
    pub fn auxiliary_outputs_accesses(&self) -> &[AuxiliaryGraphAccess] {
        self.auxiliary_outputs.accesses()
    }
}
