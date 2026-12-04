use crate::{
    canvas_scene::{CanvasSceneEnvironment, EnvironmentMode},
    canvas_wgpu::resource_budget::ResourceBudget,
    production::RenderEnvironmentAsset,
};
use xor_asset::EnvironmentPayload;

pub(super) use crate::canvas_wgpu::scene::environment::{
    capabilities::EnvironmentCapabilities,
    dispatch::DiffuseDispatch,
    layout::EnvironmentLayout,
    plan::{EnvironmentFramePlan, EnvironmentPlanInputs, EnvironmentPlanningBase, PlanAction},
    recipes::{DEFAULT_MAX_EVALUATIONS, RecipeKind, RecipePlan},
    state::EnvironmentState,
};

pub(super) fn capabilities(limits: wgpu::Limits) -> EnvironmentCapabilities {
    EnvironmentCapabilities::new(limits, wgpu::Features::empty())
}

pub(super) fn layout(caps: &EnvironmentCapabilities, width: u32) -> EnvironmentLayout {
    EnvironmentLayout::new(caps, [width, width / 2], u64::from(width).pow(2) * 4).unwrap()
}

pub(super) fn state(caps: EnvironmentCapabilities, quota: u64) -> EnvironmentState {
    EnvironmentState::new(
        caps,
        ResourceBudget::with_initial(quota, 0).0,
        DEFAULT_MAX_EVALUATIONS,
    )
}

pub(super) fn asset() -> RenderEnvironmentAsset {
    let payload = EnvironmentPayload::from_rgba32f(
        2,
        1,
        vec![[1.0, 2.0, 3.0, 1.0]; 2].into(),
        Default::default(),
    )
    .unwrap();
    RenderEnvironmentAsset::from_payload("e37-cpu-plan", "sky", 1, payload).unwrap()
}

pub(super) fn hdr_input(asset: &RenderEnvironmentAsset) -> CanvasSceneEnvironment {
    CanvasSceneEnvironment {
        mode: EnvironmentMode::HdrIbl,
        asset_key: Some(asset.asset_key().clone()),
        ..Default::default()
    }
}

pub(super) fn inputs<'a>(
    assets: &'a [RenderEnvironmentAsset],
    input: &'a CanvasSceneEnvironment,
) -> EnvironmentPlanInputs<'a> {
    EnvironmentPlanInputs {
        assets,
        input,
        has_renderable_views: true,
        max_chunk_bytes: 65_536,
        base: EnvironmentPlanningBase::Current,
        environment_replay: Default::default(),
    }
}

pub(super) fn recipes(plan: &EnvironmentFramePlan) -> &RecipePlan {
    match &plan.action {
        PlanAction::ReplaceHdr(new) => &new.recipes,
        _ => panic!("无GPU资源的HDR纯计划必须产生完整新版本"),
    }
}

/// 拒绝前后观察真实CPU状态及预算，不能用空占位GPU句柄伪造Ready版本。
pub(super) fn snapshot(state: &EnvironmentState) -> serde_json::Value {
    serde_json::json!({
        "dispatch": state.diffuse_dispatch.lanes_per_output(),
        "locked": state.diffuse_force_locked,
        "version": state.version_id,
        "next": state.next_version,
        "rebuild": state.authoritative_rebuild_required(),
        "budget": state.budget.used_bytes(),
        "empty_owners": [state.bank.is_none(), state.hdr.is_none(), state.dfg.is_none(),
                         state.pipelines.is_none(), state.scheduled_cook.is_none()],
        "diagnostics": state.stats(),
    })
}
