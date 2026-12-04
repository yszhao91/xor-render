use super::support::*;
use crate::{canvas_scene::CanvasSceneEnvironment, canvas_wgpu::CanvasRenderError};

#[test]
fn invalid_force_has_no_side_effect_and_does_not_consume_the_one_time_choice() {
    for lanes in [0, 2, 63, 65, u32::MAX] {
        let mut state = state(capabilities(Default::default()), u64::MAX);
        let before = snapshot(&state);
        assert!(matches!(
            state.test_force_diffuse_workgroup_lanes(lanes),
            Err(CanvasRenderError::InvalidEnvironment { .. })
        ));
        assert_eq!(snapshot(&state), before);
        state.test_force_diffuse_workgroup_lanes(64).unwrap();
        assert_eq!(state.diffuse_dispatch, DiffuseDispatch::Workgroup64);
    }
}

#[test]
fn a_successful_fresh_choice_locks_the_whole_state_even_before_first_plan() {
    let assets = [asset()];
    let input = hdr_input(&assets[0]);
    for lanes in [1, 64] {
        let mut state = state(capabilities(Default::default()), u64::MAX);
        state.test_force_diffuse_workgroup_lanes(lanes).unwrap();
        let before = snapshot(&state);
        for again in [lanes, if lanes == 1 { 64 } else { 1 }] {
            assert!(matches!(
                state.test_force_diffuse_workgroup_lanes(again),
                Err(CanvasRenderError::InvalidEnvironment { .. })
            ));
            assert_eq!(snapshot(&state), before);
        }
        let plan = state.plan(inputs(&assets, &input)).unwrap();
        assert_eq!(recipes(&plan).diffuse_dispatch.lanes_per_output(), lanes);
        drop(plan);
        assert_eq!(state.budget.used_bytes(), 0);
    }
}

#[test]
fn unsupported_force_preserves_original_serial_plan_and_choice_availability() {
    let assets = [asset()];
    let input = hdr_input(&assets[0]);
    for limits in [
        wgpu::Limits {
            max_compute_workgroup_storage_size: 1023,
            ..Default::default()
        },
        wgpu::Limits {
            max_compute_workgroups_per_dimension: 31,
            ..Default::default()
        },
    ] {
        let mut state = state(capabilities(limits), u64::MAX);
        let before = snapshot(&state);
        assert!(matches!(
            state.test_force_diffuse_workgroup_lanes(64),
            Err(CanvasRenderError::UnsupportedGpuEnvironment { .. })
        ));
        assert_eq!(snapshot(&state), before);
        state.test_force_diffuse_workgroup_lanes(1).unwrap();
        let plan = state.plan(inputs(&assets, &input)).unwrap();
        assert_eq!(
            recipes(&plan).diffuse_dispatch,
            DiffuseDispatch::SerialPixels
        );
    }
}

#[test]
fn uncommitted_fallback_and_hdr_plan_tickets_prevent_changing_mode_until_refunded() {
    let assets = [asset()];
    let hdr = hdr_input(&assets[0]);
    let fallback = CanvasSceneEnvironment::default();
    for input in [&fallback, &hdr] {
        let mut state = state(capabilities(Default::default()), u64::MAX);
        let plan = state.plan(inputs(&assets, input)).unwrap();
        assert_eq!(state.budget.used_bytes(), plan.new_capacity_bytes);
        assert!(plan.new_capacity_bytes > 0);
        let before = snapshot(&state);
        assert!(matches!(
            state.test_force_diffuse_workgroup_lanes(64),
            Err(CanvasRenderError::InvalidEnvironment { .. })
        ));
        assert_eq!(snapshot(&state), before);
        drop(plan);
        assert_eq!(state.budget.used_bytes(), 0);
        state.test_force_diffuse_workgroup_lanes(64).unwrap();
    }
}

#[test]
fn no_render_rebuild_and_dropped_retries_keep_the_selected_recipe_mode() {
    let assets = [asset()];
    let input = hdr_input(&assets[0]);
    let mut state = state(capabilities(Default::default()), u64::MAX);
    let mut empty = inputs(&assets, &input);
    empty.has_renderable_views = false;
    empty.base = EnvironmentPlanningBase::AuthoritativeRebuild;
    let no_render = state.plan(empty).unwrap();
    assert!(matches!(
        no_render.action,
        PlanAction::NoRender {
            rebuild_requested: true
        }
    ));
    assert_eq!(
        (no_render.new_capacity_bytes, no_render.staging_bytes),
        (0, 0)
    );
    // NoRender不拿票据也不锁模式，允许fresh一次选择；提交仅保留独立重建标志。
    state.test_force_diffuse_workgroup_lanes(64).unwrap();
    state.commit_no_render(true);
    assert!(state.authoritative_rebuild_required());
    let selected = snapshot(&state);
    assert!(matches!(
        state.test_force_diffuse_workgroup_lanes(1),
        Err(CanvasRenderError::InvalidEnvironment { .. })
    ));
    assert_eq!(snapshot(&state), selected);
    for base in [
        EnvironmentPlanningBase::Current,
        EnvironmentPlanningBase::AuthoritativeRebuild,
    ] {
        for _ in 0..2 {
            let mut request = inputs(&assets, &input);
            request.base = base;
            let plan = state.plan(request).unwrap();
            assert_eq!(
                recipes(&plan).diffuse_dispatch,
                DiffuseDispatch::Workgroup64
            );
            assert_eq!(
                (plan.recipe_count, plan.evaluation_count),
                (128, 92_804_600)
            );
            assert_eq!(plan.new_capacity_bytes, 8_798_376);
            drop(plan);
            assert_eq!(snapshot(&state), selected);
        }
    }
    // 本合同只验证纯计划重试；实际Ready、取消Copy重放仍必须使用真实GPU owner。
}

#[test]
fn quota_refusal_preserves_the_locked_mode_and_refunds_all_plan_resources() {
    let assets = [asset()];
    let input = hdr_input(&assets[0]);
    for lanes in [1, 64] {
        let mut state = state(capabilities(Default::default()), 8_798_375);
        state.test_force_diffuse_workgroup_lanes(lanes).unwrap();
        let before = snapshot(&state);
        assert!(matches!(
            state.plan(inputs(&assets, &input)),
            Err(CanvasRenderError::GpuResourceBudgetExceeded {
                requested_bytes: 8_798_376,
                reserved_bytes: 0,
                max_bytes: 8_798_375,
                ..
            })
        ));
        assert_eq!(snapshot(&state), before);
        assert!(matches!(
            state.test_force_diffuse_workgroup_lanes(if lanes == 1 { 64 } else { 1 }),
            Err(CanvasRenderError::InvalidEnvironment { .. })
        ));
        assert_eq!(snapshot(&state), before);
    }
}
