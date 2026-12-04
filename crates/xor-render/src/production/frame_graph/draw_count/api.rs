//! Count图扩展只消费已验证的实际目录，不把requested开关当成生产Pass。
use super::DrawCountGraphLayout;
use crate::production::frame_graph::*;
use std::sync::Arc;

impl CompiledProductionGraph {
    /// 原资产/CSM规则完整保留；真实Count源与outputs再加入同一producer→HDR拓扑。
    #[allow(clippy::too_many_arguments)]
    pub fn compile_with_draw_count_resources(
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
        count: Arc<DrawCountGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        count.validate(config, mesh_lod)?;
        let mut compiled = Self::compile_with_shadow_csm_resources(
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
        )?;
        if !count.enabled() {
            return Ok(compiled);
        }
        let (graph, mapped) = super::super::assembly::scene::build_with_draw_count_resources(
            config,
            compiled.environment,
            compiled.environment_batch.as_ref(),
            compiled.occlusion,
            compiled.mesh_lod,
            &compiled.geometry_pages,
            &compiled.shadow_families,
            &compiled.materials,
            &compiled.shadow_casters,
            &compiled.shadow_csm,
            &count,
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
        compiled.draw_count = count;
        Ok(compiled)
    }

    /// 纯缓存key；GPU句柄和凭证仍由相同Count owner持有。
    pub fn draw_count_layout(&self) -> &Arc<DrawCountGraphLayout> {
        &self.draw_count
    }
}
