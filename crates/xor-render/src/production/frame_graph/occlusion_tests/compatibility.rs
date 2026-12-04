//! Disabled逐资源/访问对照冻结前真实装配，不仅比较Pass数量或同一路径包装。
use super::support::*;

#[test]
fn disabled_graph_matches_frozen_original_resources_accesses_and_order() {
    for config in [ProductionRendererConfig::default(), quiet_config()] {
        for environment in [
            EnvironmentGraphState::Legacy,
            EnvironmentGraphState::Fallback,
            EnvironmentGraphState::Ready,
            EnvironmentGraphState::Cook {
                dfg_required: false,
            },
            EnvironmentGraphState::Cook { dfg_required: true },
        ] {
            let (original, original_mapped) =
                super::super::legacy_occlusion_baseline::build(config, environment);
            let (actual, actual_mapped) = super::super::assembly::build_with_occlusion(
                config,
                environment,
                None,
                OcclusionGraphState::Disabled,
            );
            assert_eq!(canonical(&actual), canonical(&original));
            assert_eq!(actual_mapped, original_mapped);
            assert_eq!(
                actual.topological_sort().unwrap(),
                original.topological_sort().unwrap()
            );
            let legacy =
                CompiledProductionGraph::compile_with_environment(config, environment).unwrap();
            let explicit = CompiledProductionGraph::compile_with_environment_and_occlusion(
                config,
                environment,
                OcclusionGraphState::Disabled,
            )
            .unwrap();
            assert_eq!(legacy, explicit);
            assert_eq!(legacy.occlusion_state(), OcclusionGraphState::Disabled);
        }
    }
    assert_eq!(
        CompiledProductionGraph::compile(ProductionRendererConfig::default())
            .unwrap()
            .occlusion_state(),
        OcclusionGraphState::Disabled
    );
}

#[test]
fn bounded_disabled_preserves_all_original_accesses_and_batch_values() {
    for scope in [
        EnvironmentBatchScope::Idle,
        EnvironmentBatchScope::SourceCopy,
        EnvironmentBatchScope::Cook,
    ] {
        let plan = batch(scope);
        let config = quiet_config();
        let old =
            CompiledProductionGraph::compile_with_environment_batch(config, plan.clone()).unwrap();
        let new = CompiledProductionGraph::compile_with_environment_batch_and_occlusion(
            config,
            plan.clone(),
            OcclusionGraphState::Disabled,
        )
        .unwrap();
        assert_eq!(old, new);
        let (original, _) = super::super::legacy_occlusion_baseline::build_batch(
            config,
            old.environment_state(),
            Some(&plan),
        );
        let (actual, _) = super::super::assembly::build_with_occlusion(
            config,
            new.environment_state(),
            Some(&plan),
            OcclusionGraphState::Disabled,
        );
        assert_eq!(canonical(&actual), canonical(&original));
        assert_eq!(
            actual.topological_sort().unwrap(),
            original.topological_sort().unwrap()
        );
        assert_eq!(new.environment_batch(), Some(&plan));
    }
}

#[test]
fn no_render_and_over_limit_states_are_rejected_before_assembly() {
    for view_count in [0, MAX_OCCLUSION_GRAPH_VIEWS + 1, usize::MAX] {
        for seed_nonempty in [false, true] {
            assert!(matches!(
                CompiledProductionGraph::compile_with_environment_and_occlusion(
                    quiet_config(),
                    EnvironmentGraphState::Legacy,
                    OcclusionGraphState::Render {
                        seed_nonempty,
                        view_count
                    },
                ),
                Err(ProductionGraphError::InvalidGraph(_))
            ));
        }
    }
    for view_count in [1, MAX_OCCLUSION_GRAPH_VIEWS] {
        let state = OcclusionGraphState::Render {
            seed_nonempty: false,
            view_count,
        };
        let graph = CompiledProductionGraph::compile_with_environment_and_occlusion(
            quiet_config(),
            EnvironmentGraphState::Legacy,
            state,
        )
        .unwrap();
        assert_eq!(graph.occlusion_state(), state);
    }
}
