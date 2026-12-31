//! 已准入caster目录进入唯一生产图；原无设备API继续默认direct。
use super::ShadowCasterGraphLayout;
use crate::production::frame_graph::*;
use std::sync::Arc;
impl CompiledProductionGraph {
    /// 所有未来资源必须来自同一纯计划，旧owner未退款前不能抵扣新分配。
    #[allow(clippy::too_many_arguments)]
    pub fn compile_with_shadow_casters(
        config: crate::production::ProductionRendererConfig,
        environment: EnvironmentGraphState,
        batch: Option<EnvironmentBatchGraphPlan>,
        occlusion: OcclusionGraphState,
        mesh_lod: MeshLodGraphState,
        geometry: Arc<[GeometryGraphPage]>,
        shadows: Arc<[ShadowGraphFamily]>,
        materials: Arc<MaterialGraphLayout>,
        casters: Arc<ShadowCasterGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        casters.validate(config.shadows_enabled())?;
        if casters.enabled()
            && (usize::try_from(casters.family_count).ok() != Some(shadows.len())
                || shadows
                    .iter()
                    .any(|family| family.cascade_count != casters.cascade_count)
                || casters.cascade_count > 1)
        {
            return Err(ProductionGraphError::InvalidGraph(
                "caster输出族数与实际ShadowFamily不一致".into(),
            ));
        }
        Self {
            environment,
            environment_batch: batch,
            occlusion,
            mesh_lod,
            geometry_pages: geometry,
            shadow_families: shadows,
            materials,
            shadow_casters: casters,
            ..super::super::empty::graph()
        }
        .compile_inputs(config)
    }
    /// 纯图身份不替代buffer/lease所有权；实际所有者由renderer和旧host共同保留。
    pub fn shadow_caster_layout(&self) -> &Arc<ShadowCasterGraphLayout> {
        &self.shadow_casters
    }
}
