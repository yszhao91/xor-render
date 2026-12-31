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
        Self {
            environment,
            environment_batch: batch,
            occlusion,
            mesh_lod,
            geometry_pages: geometry,
            shadow_families: shadows,
            materials,
            shadow_casters: casters,
            shadow_csm: csm,
            draw_count: count,
            ..super::super::empty::graph()
        }
        .compile_inputs(config)
    }

    /// 纯缓存key；GPU句柄和凭证仍由相同Count owner持有。
    pub fn draw_count_layout(&self) -> &Arc<DrawCountGraphLayout> {
        &self.draw_count
    }
}
