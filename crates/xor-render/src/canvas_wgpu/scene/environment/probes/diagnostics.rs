//! 等待/失败保旧不是新源Ready，数值只记录同次固定计划的真实工作。
use super::{
    super::state::EnvironmentState,
    plan::{CandidateAction, EnvironmentProbeInputs, EnvironmentProbePlan},
};
use crate::production::{EnvironmentDiagnostics, ReflectionProbeDiagnostics};
pub(super) fn planned(
    p: &EnvironmentProbePlan,
    input: &EnvironmentProbeInputs<'_>,
) -> ReflectionProbeDiagnostics {
    let mut d = ReflectionProbeDiagnostics {
        sheen_global_only: true,
        ..Default::default()
    };
    for (i, author) in input.probes.iter().enumerate().filter(|(_, a)| a.enabled) {
        d.requested += 1;
        let wanted = input
            .assets
            .iter()
            .find(|a| Some(a.asset_key()) == author.asset_key.as_ref());
        let active = p.active[i].as_ref();
        let same = active
            .zip(wanted)
            .is_some_and(|(a, b)| super::selection::same_author_source(&a.asset, b));
        d.ready += u32::from(same);
        d.pending += u32::from(!same);
        d.retained_old_source += u32::from(!same && active.is_some());
    }
    d.recipe_count = p.batch.as_ref().map_or(0, |b| b.recipe_count);
    d.evaluation_count = p.evaluation_count;
    d.source_copy_bytes = p.source_copy_bytes;
    d.params_copy_bytes =
        u64::from(p.packet_lease.is_some()) * if p.parameters.is_some() { 304 } else { 64 };
    if matches!(p.action, CandidateAction::Install { .. }) || p.retry_candidate_parameters {
        d.params_copy_bytes += 64;
    }
    d.waiting_for_budget = p.diagnostics.waiting_for_budget;
    d
}
impl EnvironmentState {
    pub(in crate::canvas_wgpu::scene::environment) fn fill_probe_diagnostics(
        &self,
        stats: &mut EnvironmentDiagnostics,
    ) {
        stats.reflection_probes = self.probes.diagnostics.clone();
    }
}
