//! 校验装配后的实际资源读写关系，再按拓扑顺序生成稳定的生产 Pass。

use super::{
    assembly, CompiledProductionGraph, EnvironmentGraphState, ProductionGraphError,
    ProductionRendererConfig,
};
use crate::render_graph::{PassId, RenderGraph};
use std::collections::HashMap;

/// 保留图的拓扑顺序和原有 ID 到通道的映射。普通连续目录无需另分配索引。
pub(super) fn ordered_passes<K: Copy>(
    graph: &RenderGraph,
    mapped: &[(PassId, K)],
) -> Result<Vec<K>, ProductionGraphError> {
    let order = graph
        .topological_sort()
        .map_err(|error| ProductionGraphError::InvalidGraph(error.to_string()))?;
    let dense = mapped
        .iter()
        .enumerate()
        .all(|(index, (id, _))| id.0 == index as u64 + 1);
    if dense {
        return order
            .into_iter()
            .map(|id| {
                id.0.checked_sub(1)
                    .and_then(|index| usize::try_from(index).ok())
                    .and_then(|index| mapped.get(index))
                    .map(|(_, kind)| *kind)
                    .ok_or(ProductionGraphError::UnknownPass(id))
            })
            .collect();
    }

    // 扩展装配允许目录非连续。重复 ID 沿用原线性查询取首项的语义。
    let mut index = HashMap::with_capacity(mapped.len());
    for &(id, kind) in mapped {
        index.entry(id).or_insert(kind);
    }
    order
        .into_iter()
        .map(|id| {
            index
                .get(&id)
                .copied()
                .ok_or(ProductionGraphError::UnknownPass(id))
        })
        .collect()
}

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
    let passes = ordered_passes(&graph, &mapped)?;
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
    compiled.passes = ordered_passes(&graph, &mapped)?;
    compiled.shadow_casters = casters;
    Ok(compiled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render_graph::PassDesc;

    #[test]
    fn ordered_passes_preserve_identity_and_first_kind_for_sparse_directories() {
        let mut graph = RenderGraph::new();
        let mut add = || {
            graph.add_pass(PassDesc {
                id: PassId::new(0),
                name: String::new(),
                inputs: vec![],
                outputs: vec![],
            })
        };
        let (first, second, third) = (add(), add(), add());
        assert_eq!(
            ordered_passes(&graph, &[(first, 3), (second, 2), (third, 1)]).unwrap(),
            [3, 2, 1]
        );
        assert_eq!(
            ordered_passes(
                &graph,
                &[
                    (third, 1),
                    (PassId::new(u64::MAX), 0),
                    (second, 2),
                    (first, 3),
                    (first, 4),
                ],
            )
            .unwrap(),
            [3, 2, 1]
        );
        for mapped in [vec![(first, 3), (second, 2)], vec![(second, 2), (first, 3)]] {
            assert!(matches!(
                ordered_passes(&graph, &mapped),
                Err(ProductionGraphError::UnknownPass(id)) if id == third
            ));
        }
    }

    #[test]
    #[ignore = "仅计生产图排序及目录解释的 CPU 成本"]
    fn profile_pass_directory_projection() {
        use std::hint::black_box;
        use web_time::Instant;

        for count in [24, 64, 256, 1024] {
            let mut graph = RenderGraph::new();
            let mapped: Vec<_> = (0..count)
                .map(|index| {
                    let id = graph.add_pass(PassDesc {
                        id: PassId::new(0),
                        name: String::new(),
                        inputs: vec![],
                        outputs: vec![],
                    });
                    (id, index)
                })
                .collect();
            let expected: Vec<_> = (0..count).collect();
            for round in 0..8 {
                let sequence = if round % 2 == 0 {
                    [false, true]
                } else {
                    [true, false]
                };
                for indexed in sequence {
                    let start = Instant::now();
                    for _ in 0..128 {
                        let graph = black_box(&graph);
                        let mapped = black_box(&mapped);
                        let passes = if indexed {
                            ordered_passes(graph, mapped).unwrap()
                        } else {
                            graph
                                .topological_sort()
                                .unwrap()
                                .into_iter()
                                .map(|id| {
                                    mapped
                                        .iter()
                                        .find_map(|(key, kind)| (*key == id).then_some(*kind))
                                        .ok_or(ProductionGraphError::UnknownPass(id))
                                })
                                .collect::<Result<Vec<_>, _>>()
                                .unwrap()
                        };
                        assert_eq!(black_box(passes), expected);
                    }
                    let ns = start.elapsed().as_nanos() / 128;
                    println!("passes={count} round={round} indexed={indexed} ns={ns}");
                }
            }
        }
    }
}
