use super::support::*;

#[test]
fn actual_lod_replaces_old_visibility_and_precedes_hdr_by_output_dependencies() {
    let graph = graph(None);
    let lod = pass(&graph, ProductionPass::GpuMeshLod);
    let hdr = pass(&graph, ProductionPass::HdrForward);
    assert!(!graph.passes().any(|p| p.name == "GpuVisibility"));
    let sorted = graph.topological_sort().unwrap();
    assert!(
        sorted.iter().position(|id| *id == lod.id).unwrap()
            < sorted.iter().position(|id| *id == hdr.id).unwrap()
    );
    assert_eq!(
        names(&graph, &lod.outputs),
        [
            "indexed_indirect_arguments",
            "mesh_lod_candidate_prefix_and_counters",
            "mesh_lod_history",
            "mesh_lod_selected_levels",
            "visible_instance_ids",
        ]
    );
    assert!(lod.outputs.iter().all(|(id, mode)| {
        let expected = if graph.get_resource(*id).unwrap().name == "mesh_lod_history" {
            AccessMode::ReadWrite
        } else {
            AccessMode::Write
        };
        *mode == expected
    }));
    for name in [
        "visible_instance_ids",
        "indexed_indirect_arguments",
        "mesh_lod_visible_draw_bases",
    ] {
        assert!(names(&graph, &hdr.inputs).iter().any(|value| value == name));
    }
}

#[test]
fn lod_reads_source_and_candidate_tables_not_spatial_hierarchy_or_cpu_selected_levels() {
    let graph = graph(None);
    let lod = pass(&graph, ProductionPass::GpuMeshLod);
    assert_eq!(
        names(&graph, &lod.inputs),
        [
            "draw_object_refs",
            "mesh_lod_errors",
            "mesh_lod_history",
            "mesh_lod_route_catalog",
            "mesh_lod_scan_parameters",
            "mesh_lod_sources",
            "mesh_lod_view_parameters",
            "object_identity_meta",
            "object_transforms",
            "world_object_bounds",
        ]
    );
    assert!(lod.inputs.iter().all(|(_, mode)| *mode == AccessMode::Read));
    assert!(!graph
        .resources()
        .any(|r| r.name == "spatial_nodes_and_permutation"));
    for (id, _) in &lod.inputs {
        assert!(!graph.get_resource(*id).unwrap().transient);
    }
}

#[test]
fn shadow_graph_never_consumes_lod_visible_or_route_inputs() {
    let graph = graph(None);
    let lod = pass(&graph, ProductionPass::GpuMeshLod);
    let shadow = pass(&graph, ProductionPass::ShadowMap);
    assert!(shadow
        .inputs
        .iter()
        .all(|(input, _)| !lod.outputs.iter().any(|(output, _)| input == output)));
    assert!(!names(&graph, &shadow.inputs)
        .iter()
        .any(|name| name.starts_with("mesh_lod_")));
}
