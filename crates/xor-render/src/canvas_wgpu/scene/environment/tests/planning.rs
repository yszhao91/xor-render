use super::super::{
    plan::{EnvironmentPlanInputs, EnvironmentPlanningBase, PlanAction},
    recipes::DEFAULT_MAX_EVALUATIONS,
    state::EnvironmentState,
};
use super::capabilities;
use crate::{
    canvas_scene::{CanvasSceneEnvironment, EnvironmentMode},
    canvas_wgpu::{CanvasRenderError, resource_budget::ResourceBudget},
    production::RenderEnvironmentAsset,
};
use xor_asset::EnvironmentPayload;

fn asset(revision: u64, value: f32) -> RenderEnvironmentAsset {
    let payload = EnvironmentPayload::from_rgba32f(
        2,
        1,
        vec![[value, 2.0, 3.0, 1.0]; 2].into(),
        Default::default(),
    )
    .unwrap();
    RenderEnvironmentAsset::from_payload("e36-cpu-plan", "sky", revision, payload).unwrap()
}

fn inputs<'a>(
    assets: &'a [RenderEnvironmentAsset],
    input: &'a CanvasSceneEnvironment,
) -> EnvironmentPlanInputs<'a> {
    EnvironmentPlanInputs {
        assets,
        input,
        has_renderable_views: true,
        max_chunk_bytes: 64 * 1024,
        base: EnvironmentPlanningBase::Current,
        environment_replay: Default::default(),
    }
}

fn state(limit: u64) -> EnvironmentState {
    EnvironmentState::new(
        capabilities(),
        ResourceBudget::with_initial(limit, 0).0,
        DEFAULT_MAX_EVALUATIONS,
    )
}

#[test]
fn first_fallback_admission_is_real_120_bytes_and_plan_drop_refunds() {
    let state = state(120);
    let input = CanvasSceneEnvironment::default();
    let plan = state.plan(inputs(&[], &input)).unwrap();
    assert_eq!(plan.new_capacity_bytes, 120);
    assert_eq!(plan.staging_bytes, 0);
    assert!(!plan.cook_required);
    assert_eq!(state.budget.used_bytes(), 120);
    assert!(!state.stats().recorded);
    assert!(state.bank.is_none());
    drop(plan);
    assert_eq!(state.budget.used_bytes(), 0);
}

#[test]
fn first_fallback_one_byte_quota_refusal_cannot_mutate_current_state() {
    let state = state(119);
    assert!(matches!(
        state.plan(inputs(&[], &CanvasSceneEnvironment::default())),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            requested_bytes: 120,
            reserved_bytes: 0,
            max_bytes: 119,
            ..
        })
    ));
    assert_eq!(state.budget.used_bytes(), 0);
    assert_eq!(state.next_version, 1);
    assert!(!state.authoritative_rebuild_required());
}

#[test]
fn no_render_plan_has_no_validation_upload_allocation_or_dirty_consumption() {
    let mut state = state(0);
    let input = CanvasSceneEnvironment {
        mode: EnvironmentMode::HdrIbl,
        intensity: f32::NAN,
        ..Default::default()
    };
    let mut no_render = inputs(&[], &input);
    no_render.has_renderable_views = false;
    no_render.base = EnvironmentPlanningBase::AuthoritativeRebuild;
    let plan = state.plan(no_render).unwrap();
    assert!(matches!(
        plan.action,
        PlanAction::NoRender {
            rebuild_requested: true
        }
    ));
    assert_eq!(
        (
            plan.new_capacity_bytes,
            plan.staging_bytes,
            plan.evaluation_count
        ),
        (0, 0, 0)
    );
    assert_eq!(state.budget.used_bytes(), 0);
    assert!(!state.authoritative_rebuild_required());
    state.commit_no_render(true);
    assert!(state.authoritative_rebuild_required());
    assert!(!state.stats().recorded);
    let mut no_render = inputs(&[], &input);
    no_render.has_renderable_views = false;
    assert!(matches!(
        state.plan(no_render).unwrap().action,
        PlanAction::NoRender {
            rebuild_requested: true
        }
    ));
}

#[test]
fn no_render_commit_clears_actual_frame_events_and_preserves_snapshot_and_rebuild_flag() {
    let mut state = state(120);
    state.last.recorded = true;
    state.last.cook_required = true;
    state.last.dfg_cook_required = true;
    state.last.recipe_count = 128;
    state.last.evaluation_count = 92_804_600;
    state.last.source_uploaded_bytes = 1024 * 512 * 8;
    state.last.params_uploaded_bytes = 64;
    state.last.scalar_updates = 1;
    state.last.source_updates = 1;
    state.last.repeated_cooks = 2;
    state.last.bindings_created = 1;
    state.commit_no_render(true);
    let stats = state.stats();
    assert!(!stats.recorded && !stats.cook_required && !stats.dfg_cook_required);
    assert_eq!(
        (
            stats.recipe_count,
            stats.evaluation_count,
            stats.repeated_cooks
        ),
        (0, 0, 0)
    );
    assert_eq!(
        (
            stats.source_uploaded_bytes,
            stats.params_uploaded_bytes,
            stats.scalar_updates,
            stats.source_updates
        ),
        (0, 0, 0, 0)
    );
    assert_eq!(stats.bindings_created, 0);
    assert_eq!(stats.actual_mode, EnvironmentMode::Preview);
    assert!(stats.supported_sampling && stats.supported_cook && stats.ready);
    assert_eq!(stats.memory.current_capacity_bytes, 0);
    assert_eq!(stats.memory.live_capacity_bytes, 0);
    assert!(state.authoritative_rebuild_required());
    state.commit_no_render(false);
    assert!(state.authoritative_rebuild_required());
}

#[test]
fn hdr_plan_admits_complete_resources_and_drop_rolls_back() {
    let state = state(u64::MAX);
    let assets = [asset(1, 1.0)];
    let input = CanvasSceneEnvironment {
        mode: EnvironmentMode::HdrIbl,
        asset_key: Some(assets[0].asset_key().clone()),
        ..Default::default()
    };
    let plan = state.plan(inputs(&assets, &input)).unwrap();
    assert!(plan.cook_required);
    assert_eq!(plan.recipe_count, 128);
    assert_eq!(plan.evaluation_count, 92_804_600);
    assert_eq!(
        plan.new_capacity_bytes,
        12_992_544 - 1024 * 512 * 8 + 16 + 120
    );
    assert_eq!(plan.staging_bytes, 256 + 255 + 255 + 72);
    assert_eq!(state.stats().memory.current_capacity_bytes, 0);
    assert_eq!(
        state.stats().memory.retained_capacity_bytes,
        plan.new_capacity_bytes
    );
    assert!(state.hdr.is_none());
    drop(plan);
    assert_eq!(state.budget.used_bytes(), 0);
}

#[test]
fn missing_duplicate_identity_and_disabled_hdr_fail_before_resource_admission() {
    let mut state = state(u64::MAX);
    let assets = [asset(1, 1.0), asset(1, 2.0)];
    let input = CanvasSceneEnvironment {
        mode: EnvironmentMode::HdrIbl,
        asset_key: Some(assets[0].asset_key().clone()),
        ..Default::default()
    };
    assert!(matches!(
        state.plan(inputs(&[], &input)),
        Err(CanvasRenderError::MissingEnvironmentAsset { .. })
    ));
    assert!(matches!(
        state.plan(inputs(&assets, &input)),
        Err(CanvasRenderError::EnvironmentIdentityCollision)
    ));
    state.capabilities = capabilities().with_hdr_enabled(false);
    assert!(matches!(
        state.plan(inputs(&assets[..1], &input)),
        Err(CanvasRenderError::UnsupportedGpuEnvironment { .. })
    ));
    assert_eq!(state.budget.used_bytes(), 0);
}

#[test]
fn invalid_params_and_recipe_work_refusal_happen_before_leasing() {
    let mut state = state(u64::MAX);
    let assets = [asset(1, 1.0)];
    let mut input = CanvasSceneEnvironment {
        mode: EnvironmentMode::HdrIbl,
        asset_key: Some(assets[0].asset_key().clone()),
        ..Default::default()
    };
    input.rotation_xyzw = [0.0; 4];
    assert!(matches!(
        state.plan(inputs(&assets, &input)),
        Err(CanvasRenderError::InvalidEnvironment { .. })
    ));
    input.rotation_xyzw = [0.0, 0.0, 0.0, 1.0];
    state.max_evaluations = 1;
    assert!(matches!(
        state.plan(inputs(&assets, &input)),
        Err(CanvasRenderError::EnvironmentWorkBudgetExceeded { .. })
    ));
    assert_eq!(state.budget.used_bytes(), 0);
    assert_eq!(state.next_version, 1);
}

#[test]
fn one_storage_texture_keeps_preview_but_hdr_refuses_before_any_lease() {
    let state = EnvironmentState::new(
        super::super::capabilities::EnvironmentCapabilities::new(
            wgpu::Limits {
                max_storage_textures_per_shader_stage: 1,
                ..Default::default()
            },
            wgpu::Features::empty(),
        ),
        ResourceBudget::with_initial(120, 0).0,
        DEFAULT_MAX_EVALUATIONS,
    );
    assert!(state.capabilities.sampling_supported);
    let fallback = state
        .plan(inputs(&[], &CanvasSceneEnvironment::default()))
        .unwrap();
    assert_eq!(fallback.new_capacity_bytes, 120);
    drop(fallback);
    assert_eq!(state.budget.used_bytes(), 0);
    let assets = [asset(1, 1.0)];
    let input = CanvasSceneEnvironment {
        mode: EnvironmentMode::HdrIbl,
        asset_key: Some(assets[0].asset_key().clone()),
        ..Default::default()
    };
    assert!(matches!(
        state.plan(inputs(&assets, &input)),
        Err(CanvasRenderError::UnsupportedGpuEnvironment { .. })
    ));
    assert_eq!(state.budget.used_bytes(), 0);
    assert_eq!(state.next_version, 1);
    assert!(state.bank.is_none() && state.hdr.is_none());
}
