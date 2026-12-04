//! 最后联合扩展局部灯真实范围，不丢弃已获准Temporal/LOD/阴影/材质资源。
use super::*;
use crate::production::frame_graph::{self as fg, CompiledProductionGraph, ProductionGraphError};
use std::sync::Arc;

impl LocalLightDirectoryGraphLayout {
    /// 只能用已预付并持有配对票据的实际目录构造；图本身不持GPU owner。
    pub fn new(views: Vec<LocalLightDirectoryGraphView>) -> Result<Self, ProductionGraphError> {
        super::validation::validate(&views)?;
        Ok(Self { views })
    }
    pub fn views(&self) -> &[LocalLightDirectoryGraphView] {
        &self.views
    }
    /// 有真实联合目录才需要三个生产阶段；旧bitmap目录仍保实际访问描述。
    pub fn has_directory(&self) -> bool {
        self.views.iter().any(|v| v.directory.is_some())
    }
}
impl CompiledProductionGraph {
    /// 在其他joint资源扩展后调用，准入描述与本帧创建/复用资源始终同版。
    pub fn with_local_light_directory_resources(
        mut self,
        config: crate::production::ProductionRendererConfig,
        layout: Arc<LocalLightDirectoryGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        if (!config.gpu_local_lights && !layout.views().is_empty())
            || (layout.has_directory()
                && (!config.gpu_local_light_depth || !config.gpu_local_light_directory))
        {
            return Err(ProductionGraphError::InvalidGraph(
                "关闭灯/深度/目录的配置不能导入联合灯目录".into(),
            ));
        }
        super::validation::validate(layout.views())?;
        fg::lod::validate(config, self.occlusion, self.mesh_lod)?;
        self.draw_count.validate(config, self.mesh_lod)?;
        if self.scene_msaa != config.scene_msaa {
            return Err(ProductionGraphError::InvalidGraph(
                "灯目录不能改变主图采样配置".into(),
            ));
        }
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
            &layout,
        );
        fg::auxiliary::validate_postconditions(&graph, &mapped, &self.auxiliary_outputs)?;
        fg::temporal::access::validate_postconditions(&graph, &mapped, &self.temporal)?;
        fg::temporal::color::access::validate_postconditions(
            &graph,
            &mapped,
            &self.temporal_color,
            self.temporal_color_sources,
        )?;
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
        self.local_light_directory = layout;
        Ok(self)
    }
    /// 稳定比较actual descriptor，不逐帧遍历灯源或资产。
    pub fn local_light_directory_layout(&self) -> &Arc<LocalLightDirectoryGraphLayout> {
        &self.local_light_directory
    }
}
