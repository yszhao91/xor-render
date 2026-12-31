//! 两个作者项借用现有完整源目录；同修订冲突不得由局部源绕过原准入。
use super::super::{
    cache::HdrVersion,
    plan::{EnvironmentFramePlan, PlanAction},
    state::EnvironmentState,
    streaming::CandidateAction,
};
use crate::{
    canvas_scene::CanvasSceneReflectionProbe, canvas_wgpu::CanvasRenderError,
    production::RenderEnvironmentAsset,
};
use std::sync::Arc;

pub(super) fn selected<'a>(
    state: &EnvironmentState,
    probes: &'a [CanvasSceneReflectionProbe],
    assets: &'a [RenderEnvironmentAsset],
) -> Result<
    [Option<(&'a CanvasSceneReflectionProbe, &'a RenderEnvironmentAsset)>; 2],
    CanvasRenderError,
> {
    let mut result = [None; 2];
    for (slot, p) in probes.iter().enumerate().filter(|(_, p)| p.enabled) {
        let key = p.asset_key.as_ref().expect("作者目录已验证enabled key");
        let mut matches = assets.iter().filter(|asset| asset.asset_key() == key);
        // GUI只交真正Ready源；未到达的同id新源保旧完整版本，由诊断明确Pending。
        let Some(asset) = matches.next() else {
            continue;
        };
        if matches.next().is_some() {
            return Err(CanvasRenderError::EnvironmentIdentityCollision);
        }
        state.validate_owned_source(asset)?;
        result[slot] = Some((p, asset));
    }
    Ok(result)
}
pub(super) fn ready_version(
    state: &EnvironmentState,
    asset: &RenderEnvironmentAsset,
) -> Option<Arc<HdrVersion>> {
    state
        .probes
        .active
        .iter()
        .flatten()
        .find(|a| a.asset.shares_source_with(asset))
        .map(|a| a.version.clone())
        .or_else(|| {
            state
                .hdr
                .as_ref()
                .filter(|h| {
                    state
                        .hdr_asset
                        .as_ref()
                        .is_some_and(|a| a.shares_source_with(asset))
                        && h.version.completion.is_ready()
                        && h.version.dfg.completion.is_ready()
                })
                .map(|h| h.version.clone())
        })
}
pub(super) fn same_author_source(a: &RenderEnvironmentAsset, b: &RenderEnvironmentAsset) -> bool {
    a.asset_key() == b.asset_key()
        && a.revision() == b.revision()
        && a.content_id() == b.content_id()
}
pub(super) fn global_candidate_pending(
    state: &EnvironmentState,
    plan: &EnvironmentFramePlan,
) -> bool {
    match &plan.action {
        PlanAction::Bounded(b) => match b.action {
            // 安装和晋升都在探针的提交之前改变全局派生资源。
            CandidateAction::Install(_) | CandidateAction::Promote => true,
            CandidateAction::Retire => false,
            CandidateAction::Keep => state.stream.candidate.is_some(),
        },
        _ => state.stream.candidate.is_some(),
    }
}
pub(super) fn planned_source_bytes(plan: &EnvironmentFramePlan) -> u64 {
    match &plan.action {
        PlanAction::ReplaceHdr(p) => p.layout.panorama_bytes,
        PlanAction::Bounded(p) => p.batch.as_ref().map_or(0, |b| b.source_copy_bytes),
        _ => 0,
    }
}
