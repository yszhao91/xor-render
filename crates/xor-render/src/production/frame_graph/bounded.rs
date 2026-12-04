//! active与candidate资源身份分离；持久子资源不参与瞬时alias。
use super::{
    assembly, resources, EnvironmentBatchGraphPlan, EnvironmentBatchScope, EnvironmentGraphRole,
    EnvironmentInitializationProof, ProductionPass,
};
use crate::{AccessMode, PassId, RenderGraph, ResourceId, ResourceType};
use std::collections::HashMap;

pub(super) fn attach(
    graph: &mut RenderGraph,
    mapped: &mut Vec<(PassId, ProductionPass)>,
    plan: &EnvironmentBatchGraphPlan,
) -> Vec<(ResourceId, AccessMode)> {
    let active_reads = plan
        .active_parameters_allocation_id
        .map_or_else(Vec::new, |parameters| {
            ["diffuse", "prefilter", "dfg", "parameters", "source_cube"]
                .into_iter()
                // 版本0的source实际就是diffuse所指bank.black，不造重复资源。
                .filter(|role| *role != "source_cube" || plan.active_version_id != 0)
                .map(|role| {
                    // 参数COW不改变HDR源版本，必须按真实配对allocation区分图缓存。
                    let name = if role == "parameters" {
                        format!(
                            "environment_active_e{}_v{}_parameters_a{}",
                            plan.device_epoch, plan.active_version_id, parameters
                        )
                    } else {
                        format!(
                            "environment_active_e{}_v{}_{}",
                            plan.device_epoch, plan.active_version_id, role
                        )
                    };
                    (
                        resources::resource(
                            graph,
                            &name,
                            if role == "parameters" {
                                ResourceType::Buffer
                            } else {
                                ResourceType::Texture
                            },
                            false,
                        ),
                        AccessMode::Read,
                    )
                })
                .collect()
        });
    let mut nodes = HashMap::new();
    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    for access in &plan.accesses {
        let key = (access.role, access.mip, access.face);
        let id = *nodes.entry(key).or_insert_with(|| {
            resources::resource(
                graph,
                &format!(
                    "environment_candidate_{}_{}_{:?}_mip{}_face{:?}",
                    plan.device_epoch,
                    plan.candidate_generation,
                    access.role,
                    access.mip,
                    access.face
                ),
                if access.role == EnvironmentGraphRole::RecipeParameters {
                    ResourceType::Buffer
                } else {
                    ResourceType::Texture
                },
                false,
            )
        });
        if plan.scope != EnvironmentBatchScope::Cook {
            // 真实SourceCopy已由FrameUploads按此矩形编码；不增加虚假的渲染Pass。
            continue;
        }
        if matches!(access.mode, AccessMode::Read | AccessMode::ReadWrite)
            && access.initialized_by != Some(EnvironmentInitializationProof::EarlierInBatch)
            && !inputs.iter().any(|(input, _)| *input == id)
        {
            inputs.push((id, AccessMode::Read));
        }
        if matches!(access.mode, AccessMode::Write | AccessMode::ReadWrite)
            && !outputs.iter().any(|(output, _)| *output == id)
        {
            outputs.push((id, AccessMode::Write));
        }
    }
    if plan.scope == EnvironmentBatchScope::Cook {
        // 本批内部先写后读由原独立ComputePass scope和纯前缀计划证明。
        assembly::add_pass(
            graph,
            mapped,
            ProductionPass::EnvironmentCook,
            inputs,
            outputs,
        );
    }
    active_reads
}
