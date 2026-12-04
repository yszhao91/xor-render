//! 环境Cook的粗粒度访问合同；真正的mip/面usage scope由后端逐recipe编码。
use super::{assembly, resources, EnvironmentGraphState, ProductionPass};
use crate::{AccessMode, PassId, RenderGraph, ResourceId, ResourceType};

pub(super) fn attach(
    graph: &mut RenderGraph,
    mapped: &mut Vec<(PassId, ProductionPass)>,
    state: EnvironmentGraphState,
) -> Vec<(ResourceId, AccessMode)> {
    if state == EnvironmentGraphState::Legacy {
        return Vec::new();
    }
    let cooking = matches!(state, EnvironmentGraphState::Cook { .. });
    let dfg_cooking = matches!(state, EnvironmentGraphState::Cook { dfg_required: true });
    let diffuse = resources::resource(
        graph,
        "environment_diffuse_cube",
        ResourceType::Texture,
        cooking,
    );
    let prefilter = resources::resource(
        graph,
        "environment_prefilter_cube",
        ResourceType::Texture,
        cooking,
    );
    let dfg = resources::resource(graph, "environment_dfg", ResourceType::Texture, dfg_cooking);
    let params = resources::resource(graph, "environment_parameters", ResourceType::Buffer, false);
    // Fallback的背景与diffuse实际共用bank.black；Ready也必须保留原Cube读。
    let source = if state == EnvironmentGraphState::Fallback {
        diffuse
    } else {
        resources::resource(
            graph,
            "environment_source_cube",
            ResourceType::Texture,
            cooking,
        )
    };
    if cooking {
        let panorama =
            resources::resource(graph, "environment_panorama", ResourceType::Texture, false);
        let recipes = resources::resource(
            graph,
            "environment_recipe_parameters",
            ResourceType::Buffer,
            false,
        );
        let projection_radiance = resources::resource(
            graph,
            "environment_projection_radiance",
            ResourceType::Texture,
            true,
        );
        let projection_directions = resources::resource(
            graph,
            "environment_projection_directions",
            ResourceType::Texture,
            true,
        );
        // source_cube在这个复合Pass内部先写后读；不假称现有FrameGraph已编译subresource屏障。
        let mut outputs = vec![
            (source, AccessMode::Write),
            (projection_radiance, AccessMode::Write),
            (projection_directions, AccessMode::Write),
            (diffuse, AccessMode::Write),
            (prefilter, AccessMode::Write),
        ];
        let inputs = vec![(panorama, AccessMode::Read), (recipes, AccessMode::Read)];
        if dfg_cooking {
            outputs.push((dfg, AccessMode::Write));
        }
        assembly::add_pass(
            graph,
            mapped,
            ProductionPass::EnvironmentCook,
            inputs,
            outputs,
        );
    }
    let mut reads = vec![
        (diffuse, AccessMode::Read),
        (prefilter, AccessMode::Read),
        (dfg, AccessMode::Read),
        (params, AccessMode::Read),
    ];
    if source != diffuse {
        reads.push((source, AccessMode::Read));
    }
    reads
}
