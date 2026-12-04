use super::support::*;

#[test]
fn all_environment_batch_scopes_keep_active_only_hdr_inputs_and_actual_cook() {
    for scope in [
        EnvironmentBatchScope::Idle,
        EnvironmentBatchScope::SourceCopy,
        EnvironmentBatchScope::Cook,
    ] {
        let batch = batch(scope);
        let graph = graph(Some(&batch));
        let compiled =
            CompiledProductionGraph::compile_with_environment_batch_and_occlusion_and_lod(
                config(),
                batch.clone(),
                OcclusionGraphState::Disabled,
                MeshLodGraphState::Render,
            )
            .unwrap();
        assert_eq!(compiled.environment_batch(), Some(&batch));
        assert_eq!(compiled.mesh_lod_state(), MeshLodGraphState::Render);
        assert_eq!(
            compiled.passes().contains(&ProductionPass::EnvironmentCook),
            scope == EnvironmentBatchScope::Cook
        );
        let hdr_inputs = names(&graph, &pass(&graph, ProductionPass::HdrForward).inputs);
        for role in ["diffuse", "prefilter", "dfg"] {
            assert!(hdr_inputs.contains(&format!("environment_active_e7_v10_{role}")));
        }
        assert!(hdr_inputs.contains(&"environment_active_e7_v10_parameters_a23".to_string()));
        assert!(hdr_inputs
            .iter()
            .all(|name| !name.starts_with("environment_candidate_")));
        if scope == EnvironmentBatchScope::Cook {
            let cook = pass(&graph, ProductionPass::EnvironmentCook);
            assert_eq!(
                names(&graph, &cook.inputs),
                ["environment_candidate_7_11_Panorama_mip0_faceNone"]
            );
            assert_eq!(
                names(&graph, &cook.outputs),
                ["environment_candidate_7_11_SourceCube_mip0_faceSome(2)"]
            );
        }
        graph.topological_sort().unwrap();
    }
}

#[test]
fn joint_lod_entry_preserves_environment_batch_validation() {
    let mut cook_batch = batch(EnvironmentBatchScope::Cook);
    cook_batch.accesses[0].initialized_by = None;
    assert!(
        CompiledProductionGraph::compile_with_environment_batch_and_occlusion_and_lod(
            config(),
            cook_batch,
            OcclusionGraphState::Disabled,
            MeshLodGraphState::Render,
        )
        .is_err()
    );
    let mut source_batch = batch(EnvironmentBatchScope::SourceCopy);
    source_batch.accesses[0].extent[1] = 0;
    assert!(
        CompiledProductionGraph::compile_with_environment_batch_and_occlusion_and_lod(
            config(),
            source_batch,
            OcclusionGraphState::Disabled,
            MeshLodGraphState::Render,
        )
        .is_err()
    );
}
