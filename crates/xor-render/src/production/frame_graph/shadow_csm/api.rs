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
        casters.validate(config.shadows_enabled())?;
        csm.validate(config, &shadows, &casters)?;
        if casters.enabled()
            && (casters.family_count as usize != shadows.len()
                || shadows
                    .iter()
                    .any(|f| f.cascade_count != casters.cascade_count))
        {
            return Err(ProductionGraphError::InvalidGraph(
                "caster routes与实际shadow族/层不一致".into(),
            ));
        }
        let mut compiled = Self::compile_with_material_resources(
            config,
            environment,
            batch,
            occlusion,
            mesh_lod,
            geometry,
            shadows,
            materials,
        )?;
        if !casters.enabled() && !csm.enabled() {
            return Ok(compiled);
        }
        let (graph, mapped) = super::super::assembly::build_with_shadow_csm_resources(
            config,
            compiled.environment,
            compiled.environment_batch.as_ref(),
            compiled.occlusion,
            compiled.mesh_lod,
            &compiled.geometry_pages,
            &compiled.shadow_families,
            &compiled.materials,
            &casters,
            &csm,
        );
        compiled.passes = graph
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
        compiled.shadow_casters = casters;
        compiled.shadow_csm = csm;
        Ok(compiled)
    }
    /// 纯图key只描述访问，真实paired owners由renderer/旧命令持有。
    pub fn shadow_csm_layout(&self) -> &Arc<ShadowCsmGraphLayout> {
        &self.shadow_csm
    }
}
