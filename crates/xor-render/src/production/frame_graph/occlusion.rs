//! M1独立生产分支：真实Selection→Depth→HZB；HDR没有读取HZB，不伪造消费依赖。
use super::{assembly::add_pass, resources, ProductionPass};
use crate::{AccessMode, PassId, RenderGraph, ResourceId, ResourceType};

/// 仅实际producer启用并有renderable views时调用；旧普通帧图零新增Pass。
pub(super) fn attach(
    graph: &mut RenderGraph,
    mapped: &mut Vec<(PassId, ProductionPass)>,
    seed_nonempty: bool,
    view_count: usize,
    geometry_pages: &[(ResourceId, AccessMode)],
) {
    let input = |graph: &mut RenderGraph, name: &str| {
        (
            resources::resource(graph, name, ResourceType::Buffer, false),
            AccessMode::Read,
        )
    };
    let mut geometry_inputs = [
        "object_transform_rows",
        "object_appearance_rows",
        "draw_object_refs",
        "object_identity_meta",
        "scene_view_parameters",
    ]
    .map(|name| input(graph, name))
    .to_vec();
    geometry_inputs.extend_from_slice(geometry_pages);
    if seed_nonempty && geometry_pages.is_empty() {
        // 无实际容量的旧抽象图入口保持原合同；真实Scene只导入各实际页描述。
        geometry_inputs.extend([
            input(graph, "scene_vertices"),
            input(graph, "scene_indices"),
        ]);
    }
    if seed_nonempty {
        let refs = resources::resource(
            graph,
            "occluder_selected_draw_refs",
            ResourceType::Buffer,
            true,
        );
        let args = resources::resource(
            graph,
            "occluder_indexed_indirect_args",
            ResourceType::Buffer,
            true,
        );
        let inputs = [
            "occluder_immutable_candidates",
            "occluder_immutable_bins",
            "draw_object_refs",
            "object_identity_meta",
            "material_parameter_rows",
            "occluder_selection_parameters",
        ]
        .map(|name| input(graph, name))
        .to_vec();
        add_pass(
            graph,
            mapped,
            ProductionPass::SeedSelection,
            inputs,
            vec![(refs, AccessMode::Write), (args, AccessMode::Write)],
        );
        geometry_inputs.extend([(refs, AccessMode::Read), (args, AccessMode::Read)]);
        geometry_inputs.push(input(graph, "occluder_draw_bases"));
    }
    let mut depth_outputs = Vec::with_capacity(view_count);
    let mut hzb_outputs = Vec::with_capacity(view_count);
    let mut hzb_inputs = Vec::with_capacity(view_count * 2);
    for view in 0..view_count {
        let depth = resources::resource(
            graph,
            &format!("occluder_current_depth_{view}"),
            ResourceType::DepthStencil,
            true,
        );
        let hzb = resources::resource(
            graph,
            &format!("occluder_current_hzb_{view}"),
            ResourceType::Texture,
            true,
        );
        depth_outputs.push((depth, AccessMode::Write));
        hzb_inputs.push((depth, AccessMode::Read));
        hzb_inputs.push(input(graph, &format!("occluder_hzb_recipe_slab_{view}")));
        hzb_outputs.push((hzb, AccessMode::Write));
    }
    // 空目录实际执行clear，既不读取VB/IB，也不伪造selection写入。
    add_pass(
        graph,
        mapped,
        ProductionPass::OccluderDepth,
        if seed_nonempty {
            geometry_inputs
        } else {
            Vec::new()
        },
        depth_outputs,
    );
    add_pass(
        graph,
        mapped,
        ProductionPass::HzbBuild,
        hzb_inputs,
        hzb_outputs,
    );
    // HzbBuild内部base/mip CS依次真实读写；这里是coarse复合Pass，不能冒称subresource编译器。
}
