//! Ready不重编译；future COW、generation、batch和实际M1分支完整参与缓存身份。
use super::*;

#[test]
fn scalar_allocation_and_batch_identity_change_cannot_reuse_the_old_graph() {
    let producer = OcclusionGraphState::Render {
        seed_nonempty: true,
        view_count: 1,
    };
    let initial = batch(EnvironmentBatchScope::Idle);
    let current = CompiledProductionGraph::compile_with_environment_batch_and_occlusion(
        config(),
        initial.clone(),
        producer,
    )
    .unwrap();
    assert!(matches!(
        compile_joint(
            &current,
            config(),
            EnvironmentPlannedGraph::Bounded(initial.clone()),
            producer
        )
        .unwrap(),
        SceneFrameGraphPlan::Reuse
    ));
    let mut cow = initial.clone();
    cow.active_parameters_allocation_id = Some(24);
    let mut epoch = initial.clone();
    epoch.device_epoch += 1;
    let mut active = initial.clone();
    active.active_version_id += 1;
    for changed in [
        cow,
        epoch,
        active,
        batch(EnvironmentBatchScope::SourceCopy),
        batch(EnvironmentBatchScope::Cook),
    ] {
        let actual = replaced(
            compile_joint(
                &current,
                config(),
                EnvironmentPlannedGraph::Bounded(changed.clone()),
                producer,
            )
            .unwrap(),
        );
        assert_eq!(actual.environment_batch(), Some(&changed));
    }
    for changed in [
        OcclusionGraphState::Disabled,
        OcclusionGraphState::Render {
            seed_nonempty: false,
            view_count: 1,
        },
        OcclusionGraphState::Render {
            seed_nonempty: true,
            view_count: 2,
        },
    ] {
        assert_eq!(
            replaced(
                compile_joint(
                    &current,
                    config(),
                    EnvironmentPlannedGraph::Bounded(initial.clone()),
                    changed
                )
                .unwrap()
            )
            .occlusion_state(),
            changed
        );
    }
    let cooked = batch(EnvironmentBatchScope::Cook);
    let current = CompiledProductionGraph::compile_with_environment_batch_and_occlusion(
        config(),
        cooked.clone(),
        producer,
    )
    .unwrap();
    let mut repeated = cooked.clone();
    repeated.batch_id += 1;
    let mut candidate = cooked.clone();
    candidate.candidate_generation += 1;
    for changed in [repeated, candidate] {
        assert_eq!(
            replaced(
                compile_joint(
                    &current,
                    config(),
                    EnvironmentPlannedGraph::Bounded(changed.clone()),
                    producer
                )
                .unwrap()
            )
            .environment_batch(),
            Some(&changed)
        );
    }
}

#[test]
fn no_render_preserves_old_cache_but_cannot_schedule_a_stale_producer() {
    let producer = OcclusionGraphState::Render {
        seed_nonempty: true,
        view_count: 2,
    };
    let current = CompiledProductionGraph::compile_with_environment_and_occlusion(
        config(),
        EnvironmentGraphState::Cook { dfg_required: true },
        producer,
    )
    .unwrap();
    assert!(matches!(
        compile_joint(
            &current,
            config(),
            EnvironmentPlannedGraph::NoRender,
            OcclusionGraphState::Disabled
        )
        .unwrap(),
        SceneFrameGraphPlan::NoRender
    ));
    assert_eq!(current.occlusion_state(), producer);
    assert_eq!(
        current.environment_state(),
        EnvironmentGraphState::Cook { dfg_required: true }
    );
    assert!(
        compile_joint(
            &current,
            config(),
            EnvironmentPlannedGraph::NoRender,
            producer
        )
        .is_err()
    );
}

#[test]
fn actual_geometry_layout_arc_reuses_hot_graph_and_changed_layout_recompiles() {
    use crate::production::{GeometryGraphPage, MeshLodGraphState};
    use std::sync::Arc;
    let pages: Arc<[GeometryGraphPage]> = Arc::from([GeometryGraphPage {
        vertices: 256,
        indices: 128,
    }]);
    let current = CompiledProductionGraph::compile_with_geometry(
        config(),
        EnvironmentGraphState::Legacy,
        OcclusionGraphState::Disabled,
        MeshLodGraphState::Disabled,
        pages.clone(),
    )
    .unwrap();
    assert!(matches!(
        super::super::compile_joint_lod(
            &current,
            config(),
            EnvironmentPlannedGraph::Immediate(EnvironmentGraphState::Legacy),
            OcclusionGraphState::Disabled,
            MeshLodGraphState::Disabled,
            &pages
        )
        .unwrap(),
        SceneFrameGraphPlan::Reuse
    ));
    let changed: Arc<[GeometryGraphPage]> = Arc::from([GeometryGraphPage {
        vertices: 512,
        indices: 128,
    }]);
    let next = replaced(
        super::super::compile_joint_lod(
            &current,
            config(),
            EnvironmentPlannedGraph::Immediate(EnvironmentGraphState::Legacy),
            OcclusionGraphState::Disabled,
            MeshLodGraphState::Disabled,
            &changed,
        )
        .unwrap(),
    );
    assert!(Arc::ptr_eq(next.geometry_layout(), &changed));
}
