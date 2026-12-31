//! 从真实ENV纯plan和准入票据投影未来图；没有构造GPU资源或模拟Cook输出。
use super::super::{capabilities::EnvironmentCapabilities, recipes::DEFAULT_MAX_EVALUATIONS};
use super::*;
use crate::{
    canvas_scene::{CanvasSceneEnvironment, EnvironmentMode},
    canvas_wgpu::resource_budget::ResourceBudget,
    production::{EnvironmentBatchScope, EnvironmentUpdatePolicy, RenderEnvironmentAsset},
};

fn state(policy: EnvironmentUpdatePolicy) -> EnvironmentState {
    EnvironmentState::new_with_policy(
        EnvironmentCapabilities::new(wgpu::Limits::default(), wgpu::Features::empty()),
        ResourceBudget::with_initial(u64::MAX, 0).0,
        DEFAULT_MAX_EVALUATIONS,
        policy,
    )
}
fn asset() -> RenderEnvironmentAsset {
    let payload = xor_asset::EnvironmentPayload::from_rgba32f(
        2,
        1,
        vec![[1.0, 2.0, 3.0, 1.0]; 2].into(),
        Default::default(),
    )
    .unwrap();
    RenderEnvironmentAsset::from_payload("future-graph", "sky", 1, payload).unwrap()
}
fn inputs<'a>(
    assets: &'a [RenderEnvironmentAsset],
    input: &'a CanvasSceneEnvironment,
) -> super::super::EnvironmentPlanInputs<'a> {
    super::super::EnvironmentPlanInputs {
        assets,
        input,
        has_renderable_views: true,
        max_chunk_bytes: 65536,
        base: super::super::EnvironmentPlanningBase::Current,
        environment_replay: Default::default(),
    }
}

#[test]
fn first_immediate_hdr_projects_the_original_dfg_cook_and_drop_refunds_tickets() {
    let state = state(EnvironmentUpdatePolicy::Immediate);
    let assets = [asset()];
    let input = CanvasSceneEnvironment {
        mode: EnvironmentMode::HdrIbl,
        asset_key: Some(assets[0].asset_key().clone()),
        ..Default::default()
    };
    let plan = state.plan(inputs(&assets, &input)).unwrap();
    assert!(matches!(
        state
            .planned_graph(&plan, EnvironmentPipelineFlavor::FullBindings, None)
            .unwrap(),
        EnvironmentPlannedGraph::Immediate(EnvironmentGraphState::Cook { dfg_required: true })
    ));
    assert!(state.hdr.is_none() && state.scheduled_cook.is_none());
    assert!(state.budget.used_bytes() > 0);
    drop(plan);
    assert_eq!(state.budget.used_bytes(), 0);
}

#[test]
fn bounded_install_projects_visible_bank_parameter_ticket_and_actual_source_batch() {
    let state = state(EnvironmentUpdatePolicy::Bounded);
    let assets = [asset()];
    let input = CanvasSceneEnvironment {
        mode: EnvironmentMode::HdrIbl,
        asset_key: Some(assets[0].asset_key().clone()),
        ..Default::default()
    };
    let plan = state.plan(inputs(&assets, &input)).unwrap();
    let graph = match state
        .planned_graph(&plan, EnvironmentPipelineFlavor::FullBindings, None)
        .unwrap()
    {
        EnvironmentPlannedGraph::Bounded(graph) => graph,
        _ => panic!("必须是本帧实际有界源批"),
    };
    let PlanAction::Bounded(bounded) = &plan.action else {
        panic!("真实Bounded plan")
    };
    let super::super::streaming::CandidateAction::Install(new) = &bounded.action else {
        panic!("真实Install")
    };
    assert_eq!(graph.active_version_id, 0, "未完成候选不能接Fragment");
    assert_eq!(
        graph.active_parameters_allocation_id,
        Some(new.tickets.bank.as_ref().unwrap().params.id())
    );
    assert_ne!(
        graph.active_parameters_allocation_id,
        Some(new.tickets.params.id())
    );
    assert_eq!(graph.candidate_generation, new.version_id);
    assert_eq!(graph.batch_id, bounded.batch_id);
    assert_eq!(graph.scope, EnvironmentBatchScope::SourceCopy);
    assert_eq!(graph.accesses.len(), 1);
    assert!(state.hdr.is_none() && state.stream.candidate.is_none());
    drop(plan);
    assert_eq!(state.budget.used_bytes(), 0);
}

#[test]
fn authoritative_empty_frame_preserves_rebuild_request_without_compiling_or_leasing() {
    for policy in [
        EnvironmentUpdatePolicy::Immediate,
        EnvironmentUpdatePolicy::Bounded,
    ] {
        let mut state = state(policy);
        let invalid = CanvasSceneEnvironment {
            mode: EnvironmentMode::HdrIbl,
            intensity: f32::NAN,
            ..Default::default()
        };
        let mut input = inputs(&[], &invalid);
        input.has_renderable_views = false;
        input.base = super::super::EnvironmentPlanningBase::AuthoritativeRebuild;
        let plan = state.plan(input).unwrap();
        assert!(matches!(
            state
                .planned_graph(&plan, EnvironmentPipelineFlavor::FullBindings, None)
                .unwrap(),
            EnvironmentPlannedGraph::NoRender
        ));
        assert_eq!(state.budget.used_bytes(), 0);
        state.commit_no_render(true);
        assert!(state.authoritative_rebuild_required());
        assert!(!state.stats().recorded);
    }
}
