//! M1与有界环境独立工作；保持完整active输入和原candidate批访问。
use super::support::*;

#[test]
fn bounded_environment_keeps_active_tuple_and_candidate_dependencies_with_m1() {
    for scope in [
        EnvironmentBatchScope::Idle,
        EnvironmentBatchScope::SourceCopy,
        EnvironmentBatchScope::Cook,
    ] {
        let plan = batch(scope);
        let occlusion = OcclusionGraphState::Render {
            seed_nonempty: true,
            view_count: 2,
        };
        let config = quiet_config();
        let compiled = CompiledProductionGraph::compile_with_environment_batch_and_occlusion(
            config,
            plan.clone(),
            occlusion,
        )
        .unwrap();
        assert_eq!(compiled.environment_batch(), Some(&plan));
        assert_eq!(compiled.occlusion_state(), occlusion);
        assert_eq!(
            compiled.environment_state(),
            EnvironmentGraphState::Bounded {
                active_version_id: 10,
                candidate_generation: 11,
                batch_id: 3,
                cook_required: scope == EnvironmentBatchScope::Cook,
            }
        );
        let (graph, _) = super::super::assembly::build_with_occlusion(
            config,
            compiled.environment_state(),
            Some(&plan),
            occlusion,
        );
        let (original, _) = super::super::legacy_occlusion_baseline::build_batch(
            config,
            compiled.environment_state(),
            Some(&plan),
        );
        let hdr = pass(&graph, ProductionPass::HdrForward);
        assert_eq!(
            names(&graph, &hdr.inputs),
            names(
                &original,
                &pass(&original, ProductionPass::HdrForward).inputs
            )
        );
        let inputs = names(&graph, &hdr.inputs);
        let mut expected = [
            "environment_active_e7_v10_diffuse",
            "environment_active_e7_v10_prefilter",
            "environment_active_e7_v10_dfg",
            "environment_active_e7_v10_parameters_a23",
            "environment_active_e7_v10_source_cube",
            "directional_shadow",
        ]
        .map(|name| (name.to_string(), AccessMode::Read))
        .to_vec();
        expected.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            inputs, expected,
            "天空源cube加入active读，M1/HZB不能混入Fragment"
        );
        let sky = resource(&graph, "environment_active_e7_v10_source_cube");
        assert_eq!(sky.resource_type, ResourceType::Texture);
        assert!(!sky.transient, "天空源与旧active版本沿真实owner持久保留");
        let shadow = hdr
            .inputs
            .iter()
            .find(|(id, _)| graph.get_resource(*id).unwrap().name == "directional_shadow")
            .unwrap();
        assert_eq!(shadow.1, AccessMode::Read);
        let fallback = graph.get_resource(shadow.0).unwrap();
        assert!(!fallback.transient);
        assert_eq!(
            (fallback.width, fallback.height, fallback.size),
            (Some(1), Some(1), Some(4))
        );
        assert!(graph.topological_sort().is_ok());
        assert_eq!(
            compiled.passes().contains(&ProductionPass::EnvironmentCook),
            scope == EnvironmentBatchScope::Cook
        );
        if scope == EnvironmentBatchScope::Cook {
            let cook = pass(&graph, ProductionPass::EnvironmentCook);
            let old_cook = pass(&original, ProductionPass::EnvironmentCook);
            assert_eq!(
                names(&graph, &cook.inputs),
                names(&original, &old_cook.inputs)
            );
            assert_eq!(
                names(&graph, &cook.outputs),
                names(&original, &old_cook.outputs)
            );
            assert!(cook.inputs.iter().chain(&cook.outputs).all(|(id, _)| {
                graph
                    .get_resource(*id)
                    .unwrap()
                    .name
                    .starts_with("environment_candidate_7_11_")
            }));
        }
    }
}

#[test]
fn original_batch_validation_cannot_be_bypassed_by_an_admitted_m1() {
    let config = quiet_config();
    let state = OcclusionGraphState::Render {
        seed_nonempty: true,
        view_count: 1,
    };
    let mut invalid = batch(EnvironmentBatchScope::Cook);
    invalid.accesses[0].initialized_by = None;
    let old = CompiledProductionGraph::compile_with_environment_batch(config, invalid.clone())
        .unwrap_err();
    let new = CompiledProductionGraph::compile_with_environment_batch_and_occlusion(
        config, invalid, state,
    )
    .unwrap_err();
    assert_eq!(new, old);
    let mut invalid = batch(EnvironmentBatchScope::SourceCopy);
    invalid.accesses[0].role = EnvironmentGraphRole::Diffuse;
    let old = CompiledProductionGraph::compile_with_environment_batch(config, invalid.clone())
        .unwrap_err();
    let new = CompiledProductionGraph::compile_with_environment_batch_and_occlusion(
        config, invalid, state,
    )
    .unwrap_err();
    assert_eq!(new, old);
    let naked_state = EnvironmentGraphState::Bounded {
        active_version_id: 10,
        candidate_generation: 11,
        batch_id: 3,
        cook_required: true,
    };
    assert!(
        CompiledProductionGraph::compile_with_environment_and_occlusion(config, naked_state, state)
            .is_err()
    );
}
