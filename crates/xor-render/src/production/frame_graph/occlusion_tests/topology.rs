//! 检查真实写读依赖与目录/视图角色；删除写者须触发原拓扑初始化拒绝。
use super::support::*;

#[test]
fn selection_catalog_and_depth_draw_bases_match_actual_producer_reads() {
    let mut graph = build(OcclusionGraphState::Render {
        seed_nonempty: true,
        view_count: 1,
    });
    let selection = pass(&graph, ProductionPass::SeedSelection);
    let expected = [
        "draw_object_refs",
        "material_parameter_rows",
        "object_identity_meta",
        "occluder_immutable_bins",
        "occluder_immutable_candidates",
        "occluder_selection_parameters",
    ]
    .map(|name| (name.into(), AccessMode::Read));
    assert_eq!(names(&graph, &selection.inputs), expected);
    assert_eq!(selection.outputs.len(), 2);
    for name in [
        "occluder_selected_draw_refs",
        "occluder_indexed_indirect_args",
    ] {
        let resource = resource(&graph, name);
        assert_eq!(resource.resource_type, ResourceType::Buffer);
        assert!(resource.transient);
        assert_eq!(
            selection
                .outputs
                .iter()
                .filter(|(id, _)| *id == resource.id)
                .map(|(_, mode)| *mode)
                .collect::<Vec<_>>(),
            [AccessMode::Write]
        );
        assert!(pass(&graph, ProductionPass::OccluderDepth)
            .inputs
            .contains(&(resource.id, AccessMode::Read)));
    }
    let depth = pass(&graph, ProductionPass::OccluderDepth);
    let expected = [
        "draw_object_refs",
        "object_appearance_rows",
        "object_identity_meta",
        "object_transform_rows",
        "occluder_draw_bases",
        "occluder_indexed_indirect_args",
        "occluder_selected_draw_refs",
        "scene_indices",
        "scene_vertices",
        "scene_view_parameters",
    ]
    .map(|name| (name.into(), AccessMode::Read));
    assert_eq!(names(&graph, &depth.inputs), expected);
    let bases = resource(&graph, "occluder_draw_bases");
    assert_eq!(bases.resource_type, ResourceType::Buffer);
    assert!(!bases.transient);
    let selection_id = selection.id;
    graph.remove_pass(selection_id);
    assert!(
        graph.topological_sort().is_err(),
        "真实目录RAW依赖缺少首写不能编译"
    );
}

#[test]
fn two_view_depth_and_hzb_accesses_form_real_topology_without_hdr_consumption() {
    let mut graph = build(OcclusionGraphState::Render {
        seed_nonempty: true,
        view_count: 2,
    });
    let depth = pass(&graph, ProductionPass::OccluderDepth);
    let hzb = pass(&graph, ProductionPass::HzbBuild);
    let hdr = pass(&graph, ProductionPass::HdrForward);
    assert_eq!(
        (depth.outputs.len(), hzb.inputs.len(), hzb.outputs.len()),
        (2, 4, 2)
    );
    for view in 0..2 {
        let depth_resource = resource(&graph, &format!("occluder_current_depth_{view}"));
        let hzb_resource = resource(&graph, &format!("occluder_current_hzb_{view}"));
        let slab = resource(&graph, &format!("occluder_hzb_recipe_slab_{view}"));
        assert_eq!(depth_resource.resource_type, ResourceType::DepthStencil);
        assert_eq!(hzb_resource.resource_type, ResourceType::Texture);
        assert!(depth_resource.transient && hzb_resource.transient);
        assert!(depth
            .outputs
            .contains(&(depth_resource.id, AccessMode::Write)));
        assert!(hzb.inputs.contains(&(depth_resource.id, AccessMode::Read)));
        assert!(hzb.inputs.contains(&(slab.id, AccessMode::Read)));
        assert!(hzb.outputs.contains(&(hzb_resource.id, AccessMode::Write)));
        assert!(!hdr
            .inputs
            .iter()
            .any(|(id, _)| *id == hzb_resource.id || *id == depth_resource.id));
    }
    let order = graph.topological_sort().unwrap();
    let at = |kind| {
        order
            .iter()
            .position(|id| *id == pass(&graph, kind).id)
            .unwrap()
    };
    assert!(at(ProductionPass::SeedSelection) < at(ProductionPass::OccluderDepth));
    assert!(at(ProductionPass::OccluderDepth) < at(ProductionPass::HzbBuild));
    assert!(at(ProductionPass::HzbBuild) < at(ProductionPass::HdrForward));
    let depth_id = depth.id;
    graph.remove_pass(depth_id);
    assert!(
        graph.topological_sort().is_err(),
        "HZB必须读取已经由本帧实际clear/draw写入的Depth"
    );
}

#[test]
fn empty_seed_omits_selection_and_geometry_reads_but_clear_initializes_each_hzb() {
    let state = OcclusionGraphState::Render {
        seed_nonempty: false,
        view_count: 2,
    };
    let mut graph = build(state);
    assert!(graph.passes().all(|pass| pass.name != "SeedSelection"));
    assert!(graph.resources().all(|resource| !matches!(
        resource.name.as_str(),
        "occluder_selected_draw_refs" | "occluder_indexed_indirect_args" | "occluder_draw_bases"
    )));
    let depth = pass(&graph, ProductionPass::OccluderDepth);
    assert!(
        depth.inputs.is_empty(),
        "clear不假读VB/IB或未写的selection目录"
    );
    assert_eq!(depth.outputs.len(), 2);
    let depth_id = depth.id;
    let compiled = CompiledProductionGraph::compile_with_environment_and_occlusion(
        quiet_config(),
        EnvironmentGraphState::Legacy,
        state,
    )
    .unwrap();
    assert_eq!(
        compiled.passes(),
        &[
            ProductionPass::OccluderDepth,
            ProductionPass::HzbBuild,
            ProductionPass::HdrForward,
            ProductionPass::Tonemap
        ]
    );
    graph.remove_pass(depth_id);
    assert!(graph.topological_sort().is_err());
}
