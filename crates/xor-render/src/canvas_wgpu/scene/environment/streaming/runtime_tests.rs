//! 纯逻辑取消、完成快照及CPU描述缓存；真实GPU回执/发布另由设备测试验证。
use super::super::{capabilities::EnvironmentCapabilities, state::EnvironmentState};
use super::{
    completion::{CookBatchToken, candidate_is_complete},
    types::CandidateProgressSnapshot,
};
use crate::{
    canvas_wgpu::resource_budget::ResourceBudget,
    production::{EnvironmentUpdatePolicy, RenderEnvironmentAsset},
};
use std::sync::Arc;

#[test]
fn cancelled_cook_attempt_retries_without_copy_or_other_batch_completing_it() {
    let cook = CookBatchToken::default();
    let unrelated = CookBatchToken::default();
    let attempt = cook.begin();
    assert!(cook.is_pending() && !cook.is_completed());
    let other = unrelated.begin();
    other.completed();
    drop(other);
    assert!(cook.is_pending() && !cook.is_completed());
    drop(attempt);
    assert!(!cook.is_pending() && !cook.is_completed());
    let retry = cook.begin();
    retry.completed();
    drop(retry);
    assert!(cook.is_completed() && !cook.is_pending());
}

#[test]
fn completion_is_monotonic_when_callback_guard_and_observers_drop() {
    let token = CookBatchToken::default();
    let observer = token.clone();
    let guard = token.begin();
    guard.completed();
    drop(token);
    drop(guard);
    assert!(observer.is_completed() && !observer.is_pending());
}

#[test]
fn all_source_copy_complete_never_advances_unfinished_recipes_or_params() {
    let progress = CandidateProgressSnapshot {
        source_rows_completed: 2048,
        recipe_prefix_completed: 127,
        batch_pending: false,
    };
    assert!(!candidate_is_complete(progress, 2048, 128, true));
    let all_recipes = CandidateProgressSnapshot {
        recipe_prefix_completed: 128,
        ..progress
    };
    assert!(!candidate_is_complete(all_recipes, 2048, 128, false));
    assert!(candidate_is_complete(all_recipes, 2048, 128, true));
    let missing_row = CandidateProgressSnapshot {
        source_rows_completed: 2047,
        ..all_recipes
    };
    assert!(!candidate_is_complete(missing_row, 2048, 128, true));
}

#[test]
fn fixed_parameters_fact_does_not_rewrite_current_plan_when_later_fact_completes() {
    let progress = CandidateProgressSnapshot {
        source_rows_completed: 1,
        recipe_prefix_completed: 128,
        batch_pending: false,
    };
    let current_plan_complete = candidate_is_complete(progress, 1, 128, false);
    let next_plan_complete = candidate_is_complete(progress, 1, 128, true);
    assert!(!current_plan_complete);
    assert!(next_plan_complete);
}

fn state() -> EnvironmentState {
    EnvironmentState::new_with_policy(
        EnvironmentCapabilities::new(wgpu::Limits::default(), wgpu::Features::empty()),
        ResourceBudget::with_initial(u64::MAX, 0).0,
        192 * 1024 * 1024,
        EnvironmentUpdatePolicy::Bounded,
    )
}

fn asset(revision: u64) -> RenderEnvironmentAsset {
    let payload = xor_asset::EnvironmentPayload::from_rgba32f(
        2,
        1,
        vec![[1.0, 2.0, 3.0, 1.0]; 2].into(),
        Default::default(),
    )
    .unwrap();
    RenderEnvironmentAsset::from_payload("e39-runtime", "sky", revision, payload).unwrap()
}

#[test]
fn deferred_descriptor_reuses_validated_cpu_plan_without_gpu_or_tickets() {
    let mut state = state();
    let source = asset(1);
    let first = state.request_descriptor(&source, true).unwrap();
    state.stream.request_cache = Some(first.clone());
    let second = state.request_descriptor(&source, true).unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    assert!(Arc::ptr_eq(
        &second,
        &state.request_descriptor(&source, true).unwrap()
    ));
    assert_eq!(state.budget.used_bytes(), 0);
    assert!(state.bank.is_none() && state.hdr.is_none() && state.pipelines.is_none());
}

#[test]
fn descriptor_invalidates_source_dfg_device_limits_and_evaluation_contract() {
    let mut state = state();
    let source = asset(1);
    let first = state.request_descriptor(&source, true).unwrap();
    state.stream.request_cache = Some(first.clone());
    assert!(!Arc::ptr_eq(
        &first,
        &state.request_descriptor(&asset(2), true).unwrap()
    ));
    let dfg_reused = state.request_descriptor(&source, false).unwrap();
    assert!(!Arc::ptr_eq(&first, &dfg_reused));
    assert_eq!(
        first.recipes.evaluations - dfg_reused.recipes.evaluations,
        128 * 128 * 512
    );
    state.capabilities.limits.max_buffer_size -= 256;
    assert!(!Arc::ptr_eq(
        &first,
        &state.request_descriptor(&source, true).unwrap()
    ));
    state.max_evaluations = 1;
    assert!(state.request_descriptor(&source, true).is_err());
    assert_eq!(state.budget.used_bytes(), 0);
}
