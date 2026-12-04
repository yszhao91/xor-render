pub(super) use super::super::*;
pub(super) use crate::{AccessMode, PassDesc, RenderGraph, ResourceId};

pub(super) fn config() -> ProductionRendererConfig {
    ProductionRendererConfig {
        gpu_visibility: true,
        gpu_spatial_visibility: true,
        gpu_local_lights: false,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(super) fn graph(batch: Option<&EnvironmentBatchGraphPlan>) -> RenderGraph {
    super::super::assembly::build_with_lod(
        config(),
        EnvironmentGraphState::Ready,
        batch,
        OcclusionGraphState::Disabled,
        MeshLodGraphState::Render,
    )
    .0
}

pub(super) fn pass(graph: &RenderGraph, kind: ProductionPass) -> &PassDesc {
    graph
        .passes()
        .find(|value| value.name == format!("{kind:?}"))
        .unwrap()
}

pub(super) fn names(graph: &RenderGraph, accesses: &[(ResourceId, AccessMode)]) -> Vec<String> {
    let mut names = accesses
        .iter()
        .map(|(id, _)| graph.get_resource(*id).unwrap().name.clone())
        .collect::<Vec<_>>();
    names.sort();
    names
}

pub(super) fn canonical(graph: &RenderGraph) -> serde_json::Value {
    let mut resources = graph.resources().collect::<Vec<_>>();
    resources.sort_by_key(|resource| resource.id.0);
    let mut passes = graph.passes().collect::<Vec<_>>();
    passes.sort_by_key(|pass| pass.id.0);
    serde_json::json!({"resources":resources,"passes":passes})
}

pub(super) fn batch(scope: EnvironmentBatchScope) -> EnvironmentBatchGraphPlan {
    let accesses = match scope {
        EnvironmentBatchScope::Idle => vec![],
        EnvironmentBatchScope::SourceCopy => vec![EnvironmentGraphAccess {
            role: EnvironmentGraphRole::Panorama,
            recipe_index: None,
            mip: 0,
            face: None,
            origin: [0, 256],
            extent: [4096, 256],
            mode: AccessMode::Write,
            initialized_by: None,
        }],
        EnvironmentBatchScope::Cook => vec![
            EnvironmentGraphAccess {
                role: EnvironmentGraphRole::Panorama,
                recipe_index: Some(6),
                mip: 0,
                face: None,
                origin: [0, 0],
                extent: [4096, 2048],
                mode: AccessMode::Read,
                initialized_by: Some(EnvironmentInitializationProof::CompletedPrefix),
            },
            EnvironmentGraphAccess {
                role: EnvironmentGraphRole::SourceCube,
                recipe_index: Some(6),
                mip: 0,
                face: Some(2),
                origin: [0, 256],
                extent: [1024, 256],
                mode: AccessMode::Write,
                initialized_by: None,
            },
        ],
    };
    EnvironmentBatchGraphPlan {
        device_epoch: 7,
        active_version_id: 10,
        active_parameters_allocation_id: Some(23),
        candidate_generation: 11,
        batch_id: 3,
        scope,
        accesses,
    }
}
