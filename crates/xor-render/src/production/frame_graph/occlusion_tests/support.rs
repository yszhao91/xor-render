//! 图合同使用生产Pass/资源/拓扑机制；历史装配器来自冻结前实际源码。
pub(super) use super::super::*;
pub(super) use crate::{AccessMode, PassDesc, RenderGraph, ResourceDesc, ResourceId, ResourceType};

pub(super) fn quiet_config() -> ProductionRendererConfig {
    ProductionRendererConfig {
        gpu_visibility: false,
        gpu_local_lights: false,
        shadow_quality: crate::production::ShadowQuality::Disabled,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(super) fn build(occlusion: OcclusionGraphState) -> RenderGraph {
    super::super::assembly::build_with_occlusion(
        quiet_config(),
        EnvironmentGraphState::Legacy,
        None,
        occlusion,
    )
    .0
}

pub(super) fn resource<'a>(graph: &'a RenderGraph, name: &str) -> &'a ResourceDesc {
    graph.resources().find(|value| value.name == name).unwrap()
}

pub(super) fn pass(graph: &RenderGraph, kind: ProductionPass) -> &PassDesc {
    graph
        .passes()
        .find(|value| value.name == format!("{kind:?}"))
        .unwrap()
}

pub(super) fn names(
    graph: &RenderGraph,
    access: &[(ResourceId, AccessMode)],
) -> Vec<(String, AccessMode)> {
    let mut names = access
        .iter()
        .map(|(id, mode)| (graph.get_resource(*id).unwrap().name.clone(), *mode))
        .collect::<Vec<_>>();
    names.sort_by(|a, b| a.0.cmp(&b.0));
    names
}

pub(super) fn canonical(graph: &RenderGraph) -> serde_json::Value {
    let mut resources = graph.resources().collect::<Vec<_>>();
    let mut passes = graph.passes().collect::<Vec<_>>();
    resources.sort_by_key(|resource| resource.id.0);
    passes.sort_by_key(|pass| pass.id.0);
    serde_json::json!({"resources": resources, "passes": passes})
}

pub(super) fn batch(scope: EnvironmentBatchScope) -> EnvironmentBatchGraphPlan {
    let accesses = match scope {
        EnvironmentBatchScope::Idle => Vec::new(),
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
