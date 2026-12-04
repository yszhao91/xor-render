//! 所有实际ENV图分支与独立M1组合；没有用Fallback替代future Cook/Bounded。
use super::*;

#[test]
fn all_legal_future_environment_and_producer_combinations_are_compiled_before_commit() {
    let current =
        CompiledProductionGraph::compile_with_environment(config(), EnvironmentGraphState::Legacy)
            .unwrap();
    let mut expected = 0;
    let occlusions =
        std::iter::once(OcclusionGraphState::Disabled).chain((1..=16).flat_map(|view_count| {
            [
                OcclusionGraphState::Render {
                    seed_nonempty: false,
                    view_count,
                },
                OcclusionGraphState::Render {
                    seed_nonempty: true,
                    view_count,
                },
            ]
        }));
    for occlusion in occlusions {
        for environment in [
            EnvironmentGraphState::Legacy,
            EnvironmentGraphState::Fallback,
            EnvironmentGraphState::Ready,
            EnvironmentGraphState::Cook {
                dfg_required: false,
            },
            EnvironmentGraphState::Cook { dfg_required: true },
        ] {
            let oracle = CompiledProductionGraph::compile_with_environment_and_occlusion(
                config(),
                environment,
                occlusion,
            )
            .unwrap();
            let value = compile_joint(
                &current,
                config(),
                EnvironmentPlannedGraph::Immediate(environment),
                occlusion,
            )
            .unwrap();
            let actual = match value {
                SceneFrameGraphPlan::Reuse => &current,
                SceneFrameGraphPlan::Replace(ref graph) => graph,
                SceneFrameGraphPlan::NoRender => panic!("实际视图不能变空图"),
            };
            assert_eq!(actual.passes(), oracle.passes());
            assert_eq!(actual.environment_state(), environment);
            assert_eq!(actual.occlusion_state(), occlusion);
            assert_eq!(
                actual.passes().contains(&ProductionPass::EnvironmentCook),
                matches!(environment, EnvironmentGraphState::Cook { .. })
            );
            expected += 1;
        }
        for scope in [
            EnvironmentBatchScope::Idle,
            EnvironmentBatchScope::SourceCopy,
            EnvironmentBatchScope::Cook,
        ] {
            let future = batch(scope);
            let oracle = CompiledProductionGraph::compile_with_environment_batch_and_occlusion(
                config(),
                future.clone(),
                occlusion,
            )
            .unwrap();
            let actual = replaced(
                compile_joint(
                    &current,
                    config(),
                    EnvironmentPlannedGraph::Bounded(future.clone()),
                    occlusion,
                )
                .unwrap(),
            );
            assert_eq!(actual.passes(), oracle.passes());
            assert_eq!(actual.environment_batch(), Some(&future));
            assert_eq!(actual.occlusion_state(), occlusion);
            assert_eq!(
                actual.passes().contains(&ProductionPass::EnvironmentCook),
                scope == EnvironmentBatchScope::Cook
            );
            expected += 1;
        }
    }
    assert_eq!(expected, 264);
    assert_eq!(
        current.environment_state(),
        EnvironmentGraphState::Legacy,
        "纯编译不能替换旧缓存"
    );
}

#[test]
fn invalid_actual_batch_keeps_the_original_error_before_any_cache_or_scope_commit() {
    let current =
        CompiledProductionGraph::compile_with_environment(config(), EnvironmentGraphState::Ready)
            .unwrap();
    let old_passes = current.passes().to_vec();
    let producer = OcclusionGraphState::Render {
        seed_nonempty: true,
        view_count: 1,
    };
    let mut missing_prefix = batch(EnvironmentBatchScope::Cook);
    missing_prefix.accesses[0].initialized_by = None;
    let mut wrong_source = batch(EnvironmentBatchScope::SourceCopy);
    wrong_source.accesses[0].role = EnvironmentGraphRole::Diffuse;
    let mut invalid_face = batch(EnvironmentBatchScope::Cook);
    invalid_face.accesses[1].face = Some(6);
    for invalid in [missing_prefix, wrong_source, invalid_face] {
        let expected =
            CompiledProductionGraph::compile_with_environment_batch(config(), invalid.clone())
                .unwrap_err();
        let actual = compile_joint(
            &current,
            config(),
            EnvironmentPlannedGraph::Bounded(invalid),
            producer,
        )
        .err()
        .unwrap();
        assert_eq!(actual, expected, "不将已获准M1当作放行非法ENV的许可");
        assert_eq!(current.passes(), old_passes);
        assert!(current.environment_batch().is_none());
    }
}
