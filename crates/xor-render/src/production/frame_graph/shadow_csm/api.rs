//! 新实际CSM入口仍复用原环境/资产规则；完成同版校验再编译完整拓扑。
use super::ShadowCsmGraphLayout;
use crate::production::frame_graph::*;
use std::sync::Arc;
impl CompiledProductionGraph {
    /// K层array是一个实际allocation；所有Uniform、caster与材料来自获准未来计划。
    #[allow(clippy::too_many_arguments)]
    pub fn compile_with_shadow_csm_resources(
        config: crate::production::ProductionRendererConfig,
        environment: EnvironmentGraphState,
        batch: Option<EnvironmentBatchGraphPlan>,
        occlusion: OcclusionGraphState,
        mesh_lod: MeshLodGraphState,
        geometry: Arc<[GeometryGraphPage]>,
        shadows: Arc<[ShadowGraphFamily]>,
        materials: Arc<MaterialGraphLayout>,
        casters: Arc<ShadowCasterGraphLayout>,
        csm: Arc<ShadowCsmGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        Self::compile_with_draw_count_resources(
            config,
            environment,
            batch,
            occlusion,
            mesh_lod,
            geometry,
            shadows,
            materials,
            casters,
            csm,
            Arc::default(),
        )
    }
    /// 纯图key只描述访问，真实paired owners由renderer/旧命令持有。
    pub fn shadow_csm_layout(&self) -> &Arc<ShadowCsmGraphLayout> {
        &self.shadow_csm
    }
}
