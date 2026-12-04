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
        // 环境的版本化访问合同仍由原入口解释，避免第二套Bounded规则。
        let base = Self::compile_with_material_resources(
            config,
            environment,
            batch,
            occlusion,
            mesh_lod,
            geometry,
            shadows,
            materials,
        )?;
        if !casters.enabled() {
            casters.validate(config.shadows_enabled())?;
            return Ok(base);
        }
        super::super::compilation::compile_shadow_caster_resources(config, base, casters)
    }
    /// 纯图身份不替代buffer/lease所有权；实际所有者由renderer和旧host共同保留。
    pub fn shadow_caster_layout(&self) -> &Arc<ShadowCasterGraphLayout> {
        &self.shadow_casters
    }
}
