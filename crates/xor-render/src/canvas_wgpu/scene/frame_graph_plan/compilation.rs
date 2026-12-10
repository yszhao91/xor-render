//! 所有实际资源版本共同决定图复用；相机/灯参数内容变化不编译新拓扑。
use super::*;
use crate::production::EnvironmentGraphState;
#[allow(clippy::too_many_arguments)]
#[cfg(test)]
pub(super) fn compile(
    current: &CompiledProductionGraph,
    config: ProductionRendererConfig,
    environment: EnvironmentPlannedGraph,
    occlusion: OcclusionGraphState,
    lod: MeshLodGraphState,
    geometry: &std::sync::Arc<[GeometryGraphPage]>,
    shadows: std::sync::Arc<[crate::production::ShadowGraphFamily]>,
    same_shadow_owners: bool,
    materials: &std::sync::Arc<crate::production::MaterialGraphLayout>,
) -> Result<SceneFrameGraphPlan, ProductionGraphError> {
    compile_with_draw_count(
        current,
        config,
        environment,
        occlusion,
        lod,
        geometry,
        shadows,
        same_shadow_owners,
        materials,
        &std::sync::Arc::new(crate::production::ShadowCasterGraphLayout::default()),
        &std::sync::Arc::new(crate::production::ShadowCsmGraphLayout::default()),
        &std::sync::Arc::new(crate::production::DrawCountGraphLayout::default()),
        &std::sync::Arc::new(crate::production::AuxiliaryGraphLayout::default()),
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn compile_with_draw_count(
    current: &CompiledProductionGraph,
    config: ProductionRendererConfig,
    environment: EnvironmentPlannedGraph,
    occlusion: OcclusionGraphState,
    lod: MeshLodGraphState,
    geometry: &std::sync::Arc<[GeometryGraphPage]>,
    shadows: std::sync::Arc<[crate::production::ShadowGraphFamily]>,
    same_shadow_owners: bool,
    materials: &std::sync::Arc<crate::production::MaterialGraphLayout>,
    casters: &std::sync::Arc<crate::production::ShadowCasterGraphLayout>,
    csm: &std::sync::Arc<crate::production::ShadowCsmGraphLayout>,
    draw_count: &std::sync::Arc<crate::production::DrawCountGraphLayout>,
    auxiliary: &std::sync::Arc<crate::production::AuxiliaryGraphLayout>,
) -> Result<SceneFrameGraphPlan, ProductionGraphError> {
    let compatible = same_shadow_owners
        && current
            .passes()
            .contains(&crate::production::ProductionPass::BloomExtract)
            == config.bloom.enabled
        && current.auxiliary_outputs_layout() == auxiliary
        && current.draw_count_layout() == draw_count
        && current.shadow_caster_layout() == casters
        && current.shadow_csm_layout() == csm
        && std::sync::Arc::ptr_eq(current.material_layout(), materials)
        && std::sync::Arc::ptr_eq(current.geometry_layout(), geometry)
        && current.occlusion_state() == occlusion
        && current.mesh_lod_state() == lod
        && current
            .passes()
            .contains(&crate::production::ProductionPass::GpuVisibility)
            == (config.gpu_visibility && lod == MeshLodGraphState::Disabled);
    let (state, batch) = match environment {
        EnvironmentPlannedGraph::NoRender => {
            if occlusion != OcclusionGraphState::Disabled
                || lod != MeshLodGraphState::Disabled
                || casters.enabled()
                || csm.enabled()
                || draw_count.enabled()
                || auxiliary.enabled()
            {
                return Err(ProductionGraphError::InvalidGraph(
                    "空视口不能规划实际producer".into(),
                ));
            }
            return Ok(SceneFrameGraphPlan::NoRender);
        }
        EnvironmentPlannedGraph::Immediate(state) => {
            if compatible
                && current.environment_batch().is_none()
                && current.environment_state() == state
            {
                return Ok(SceneFrameGraphPlan::Reuse);
            }
            (state, None)
        }
        EnvironmentPlannedGraph::Bounded(batch) => {
            if compatible && current.environment_batch() == Some(&batch) {
                return Ok(SceneFrameGraphPlan::Reuse);
            }
            (EnvironmentGraphState::Legacy, Some(batch))
        }
    };
    CompiledProductionGraph::compile_with_draw_count_resources(
        config,
        state,
        batch,
        occlusion,
        lod,
        geometry.clone(),
        shadows,
        materials.clone(),
        casters.clone(),
        csm.clone(),
        draw_count.clone(),
    )
    .and_then(|graph| graph.with_auxiliary_outputs(config, auxiliary.clone()))
    .map(|graph| SceneFrameGraphPlan::Replace(Box::new(graph)))
}
