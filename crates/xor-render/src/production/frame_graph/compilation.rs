//! 校验装配后的实际资源读写关系，再按拓扑顺序生成稳定的生产 Pass。

use super::{
    assembly, CompiledProductionGraph, EnvironmentGraphState, ProductionGraphError,
    ProductionRendererConfig,
};

pub(super) fn compile(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
    occlusion: super::OcclusionGraphState,
    mesh_lod: super::MeshLodGraphState,
) -> Result<CompiledProductionGraph, ProductionGraphError> {
    if matches!(environment, EnvironmentGraphState::Bounded { .. }) {
        return Err(ProductionGraphError::InvalidGraph(
            "分帧状态需要真实批访问计划".into(),
        ));
    }
    compile_batch(config, environment, None, occlusion, mesh_lod)
}

pub(super) fn compile_batch(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
    environment_batch: Option<super::EnvironmentBatchGraphPlan>,
    occlusion: super::OcclusionGraphState,
    mesh_lod: super::MeshLodGraphState,
) -> Result<CompiledProductionGraph, ProductionGraphError> {
    compile_batch_with_geometry(
        config,
        environment,
        environment_batch,
        occlusion,
        mesh_lod,
        std::sync::Arc::from([]),
    )
}

pub(super) fn compile_batch_with_geometry(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
    environment_batch: Option<super::EnvironmentBatchGraphPlan>,
    occlusion: super::OcclusionGraphState,
    mesh_lod: super::MeshLodGraphState,
    geometry_pages: std::sync::Arc<[super::GeometryGraphPage]>,
) -> Result<CompiledProductionGraph, ProductionGraphError> {
    compile_scene_resources(
        config,
        environment,
        environment_batch,
        occlusion,
        mesh_lod,
        geometry_pages,
        std::sync::Arc::from([]),
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn compile_scene_resources(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
    environment_batch: Option<super::EnvironmentBatchGraphPlan>,
    occlusion: super::OcclusionGraphState,
    mesh_lod: super::MeshLodGraphState,
    geometry_pages: std::sync::Arc<[super::GeometryGraphPage]>,
    shadow_families: std::sync::Arc<[super::ShadowGraphFamily]>,
) -> Result<CompiledProductionGraph, ProductionGraphError> {
    compile_material_resources(
        config,
        environment,
        environment_batch,
        occlusion,
        mesh_lod,
        geometry_pages,
        shadow_families,
        std::sync::Arc::new(super::MaterialGraphLayout::default()),
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn compile_material_resources(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
    environment_batch: Option<super::EnvironmentBatchGraphPlan>,
    occlusion: super::OcclusionGraphState,
    mesh_lod: super::MeshLodGraphState,
    geometry_pages: std::sync::Arc<[super::GeometryGraphPage]>,
    shadow_families: std::sync::Arc<[super::ShadowGraphFamily]>,
    materials: std::sync::Arc<super::MaterialGraphLayout>,
) -> Result<CompiledProductionGraph, ProductionGraphError> {
    occlusion.validate()?;
    super::lod::validate(config, occlusion, mesh_lod)?;
    super::geometry::validate(&geometry_pages)?;
    super::shadows::validate(&shadow_families)?;
    super::materials::validate(&materials)?;
    let (graph, mapped) = assembly::build_with_material_resources(
        config,
        environment,
        environment_batch.as_ref(),
        occlusion,
        mesh_lod,
        &geometry_pages,
        &shadow_families,
        &materials,
    );
    let sorted = graph
        .topological_sort()
        .map_err(|error| ProductionGraphError::InvalidGraph(error.to_string()))?;
    let passes = sorted
        .into_iter()
        .map(|id| {
            mapped
                .iter()
                .find_map(|(mapped_id, pass)| (*mapped_id == id).then_some(*pass))
                .ok_or(ProductionGraphError::UnknownPass(id))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut compiled = super::empty::graph();
    compiled.passes = passes;
    compiled.environment = environment;
    compiled.environment_batch = environment_batch;
    compiled.occlusion = occlusion;
    compiled.mesh_lod = mesh_lod;
    compiled.scene_msaa = config.scene_msaa;
    compiled.geometry_pages = geometry_pages;
    compiled.shadow_families = shadow_families;
    compiled.materials = materials;
    Ok(compiled)
}

/// 仅扩展已通过原几何/环境/材质合同的图，caster目录再独立验证。
pub(super) fn compile_shadow_caster_resources(
    config: ProductionRendererConfig,
    mut compiled: CompiledProductionGraph,
    casters: std::sync::Arc<super::ShadowCasterGraphLayout>,
) -> Result<CompiledProductionGraph, ProductionGraphError> {
    casters.validate(config.shadows_enabled())?;
    if usize::try_from(casters.family_count).ok() != Some(compiled.shadow_families.len())
        || compiled
            .shadow_families
            .iter()
            .any(|family| family.cascade_count != casters.cascade_count)
        || casters.cascade_count > 1
    {
        return Err(ProductionGraphError::InvalidGraph(
            "caster输出族数与实际ShadowFamily不一致".into(),
        ));
    }
    let (graph, mapped) = assembly::build_with_shadow_caster_resources(
        config,
        compiled.environment,
        compiled.environment_batch.as_ref(),
        compiled.occlusion,
        compiled.mesh_lod,
        &compiled.geometry_pages,
        &compiled.shadow_families,
        &compiled.materials,
        &casters,
    );
    compiled.passes = graph
        .topological_sort()
        .map_err(|e| ProductionGraphError::InvalidGraph(e.to_string()))?
        .into_iter()
        .map(|id| {
            mapped
                .iter()
                .find_map(|(p, kind)| (*p == id).then_some(*kind))
                .ok_or(ProductionGraphError::UnknownPass(id))
        })
        .collect::<Result<Vec<_>, _>>()?;
    compiled.shadow_casters = casters;
    Ok(compiled)
}
