//! 用实际生产编译器验证future分支、原错误、完整参数/batch缓存身份；不证明GPU已执行。
mod cache;
mod combinations;
mod post_settings;
use super::*;
use crate::production::{
    EnvironmentBatchGraphPlan, EnvironmentBatchScope, EnvironmentGraphAccess, EnvironmentGraphRole,
    EnvironmentGraphState, EnvironmentInitializationProof, ProductionPass,
};

fn config() -> ProductionRendererConfig {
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

fn batch(scope: EnvironmentBatchScope) -> EnvironmentBatchGraphPlan {
    let accesses = match scope {
        EnvironmentBatchScope::Idle => Vec::new(),
        EnvironmentBatchScope::SourceCopy => vec![EnvironmentGraphAccess {
            role: EnvironmentGraphRole::Panorama,
            recipe_index: None,
            mip: 0,
            face: None,
            origin: [0, 256],
            extent: [4096, 256],
            mode: crate::AccessMode::Write,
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
                mode: crate::AccessMode::Read,
                initialized_by: Some(EnvironmentInitializationProof::CompletedPrefix),
            },
            EnvironmentGraphAccess {
                role: EnvironmentGraphRole::SourceCube,
                recipe_index: Some(6),
                mip: 0,
                face: Some(2),
                origin: [0, 256],
                extent: [1024, 256],
                mode: crate::AccessMode::Write,
                initialized_by: None,
            },
        ],
    };
    EnvironmentBatchGraphPlan {
        device_epoch: 7,
        active_version_id: 10,
        active_parameters_allocation_id: Some(23),
        candidate_generation: if scope == EnvironmentBatchScope::Idle {
            0
        } else {
            11
        },
        batch_id: if scope == EnvironmentBatchScope::Idle {
            0
        } else {
            3
        },
        scope,
        accesses,
    }
}

fn replaced(value: SceneFrameGraphPlan) -> CompiledProductionGraph {
    match value {
        SceneFrameGraphPlan::Replace(graph) => *graph,
        _ => panic!("变化分支必须预编译owned graph"),
    }
}
