//! 同一纯plan的未来/当前资源与journal目标；缓存强持全部same-paid leases。
use super::super::{
    plan::{EnvironmentFramePlan, PlanAction},
    state::EnvironmentState,
    streaming::access::{AccessRole, InitializationProof},
};
use super::{
    graph_resources as r,
    plan::{CandidateAction, EnvironmentProbePlan},
};
use crate::{
    canvas_wgpu::{
        CanvasRenderError, resource_budget::ResourceLease, uploads::ReflectionProbeReplayWrite,
    },
    production::{
        EnvironmentGraphAccess, EnvironmentGraphRole as Role,
        EnvironmentInitializationProof as Proof, ReflectionProbeGraphAccess as A,
        ReflectionProbeGraphFormat as F, ReflectionProbeGraphLayout as L,
    },
};
use std::sync::Arc;
fn role(x: AccessRole) -> (usize, Role) {
    match x {
        AccessRole::Panorama => (0, Role::Panorama),
        AccessRole::SourceCube => (1, Role::SourceCube),
        AccessRole::ProjectionRadiance => (2, Role::ProjectionRadiance),
        AccessRole::ProjectionDirections => (3, Role::ProjectionDirections),
        AccessRole::Diffuse => (4, Role::Diffuse),
        AccessRole::Prefilter => (5, Role::Prefilter),
        AccessRole::Dfg => (6, Role::Dfg),
        AccessRole::RecipeParameters => (7, Role::RecipeParameters),
    }
}
fn retain(owners: &mut Vec<ResourceLease>, lease: &ResourceLease) {
    if !owners.iter().any(|l| l.same_allocation(lease)) {
        owners.push(lease.clone());
    }
}
impl EnvironmentState {
    pub(in crate::canvas_wgpu) fn reflection_probe_graph_facts(
        &self,
        plan: &EnvironmentProbePlan,
        environment: &EnvironmentFramePlan,
        replay: &[ReflectionProbeReplayWrite],
    ) -> Result<(Arc<L>, Vec<ResourceLease>), CanvasRenderError> {
        let mut layout = L::default();
        let mut owners = Vec::new();
        for w in replay {
            retain(&mut owners, w.lease());
            let resource = match w {
                ReflectionProbeReplayWrite::Texture { lease, extent } => {
                    r::resource(lease, *extent, 1, 1, F::Rgba16Float)
                }
                ReflectionProbeReplayWrite::Parameters { lease } => r::uniform(lease),
            };
            if !layout
                .writes
                .iter()
                .any(|v| v.allocation_id == resource.allocation_id)
            {
                layout.writes.push(resource);
            }
        }
        if let Some(lease) = &plan.packet_lease {
            retain(&mut owners, lease);
            layout.writes.push(r::uniform(lease));
        }
        let candidate_params = match &plan.action {
            CandidateAction::Install { plan: new, .. } => Some(&new.tickets.params),
            _ if plan.retry_candidate_parameters => self
                .probes
                .candidate
                .as_ref()
                .map(|c| &c.work.current.version.params.lease),
            _ => None,
        };
        if let Some(lease) = candidate_params {
            retain(&mut owners, lease);
            let resource = r::uniform(lease);
            if !layout
                .writes
                .iter()
                .any(|w| w.allocation_id == resource.allocation_id)
            {
                layout.writes.push(resource);
            }
        }
        if let Some(access) = &plan.access {
            let (resources, leases) = match &plan.action {
                CandidateAction::Install { plan: new, .. } => {
                    let t = &new.tickets;
                    let dfg = t.dfg.as_ref().unwrap_or_else(|| {
                        &new.existing_dfg
                            .as_ref()
                            .expect("新候选实际DFG")
                            .binding
                            .lease
                    });
                    let resources = r::tickets(t, &new.layout, dfg);
                    let leases = vec![
                        t.panorama.clone(),
                        t.source_cube.clone(),
                        t.projection_radiance.clone(),
                        t.projection_directions.clone(),
                        t.diffuse.clone(),
                        t.prefilter.clone(),
                        dfg.clone(),
                        t.slab.clone(),
                        t.params.clone(),
                    ];
                    (resources, leases)
                }
                _ => {
                    let c = &self.probes.candidate.as_ref().expect("当批候选同版").work;
                    let s = c.current.scratch.as_ref().expect("当批scratch");
                    let mut value = r::scratch(s, &c.current.version);
                    if plan.retry_candidate_parameters {
                        value.1.push(c.current.version.params.lease.clone());
                    }
                    value
                }
            };
            for lease in leases {
                retain(&mut owners, &lease);
            }
            for x in &access.accesses {
                let (i, role) = role(x.role);
                let resource = resources[i];
                if x.recipe_index.is_none() {
                    if !layout
                        .writes
                        .iter()
                        .any(|v| v.allocation_id == resource.allocation_id)
                    {
                        layout.writes.push(resource);
                    }
                    continue;
                }
                layout.cook.push(A {
                    resource,
                    access: EnvironmentGraphAccess {
                        role,
                        recipe_index: x.recipe_index,
                        mip: x.mip,
                        face: x.face,
                        origin: x.origin,
                        extent: x.extent,
                        mode: x.mode,
                        initialized_by: x.initialized_by.map(|p| match p {
                            InitializationProof::CompletedPrefix => Proof::CompletedPrefix,
                            InitializationProof::EarlierInBatch => Proof::EarlierInBatch,
                            InitializationProof::MappedAtCreation => Proof::MappedAtCreation,
                        }),
                    },
                });
            }
        }
        if plan.parameters.is_some() {
            let params = plan.packet_lease.as_ref().cloned().unwrap_or_else(|| {
                self.binding_snapshot()
                    .expect("复用packet owner")
                    .params
                    .lease
            });
            retain(&mut owners, &params);
            layout.samples.push(r::uniform(&params));
            let black = self.future_probe_black(environment)?;
            for active in &plan.active {
                let value = active.as_ref().map(|a| &a.version.prefilter);
                if let Some(value) = value {
                    retain(&mut owners, &value.lease);
                    layout.samples.push(r::resource(
                        &value.lease,
                        [super::super::layout::PREFILTER_SIZE; 2],
                        6,
                        super::super::layout::PREFILTER_MIPS,
                        F::Rgba16Float,
                    ));
                } else {
                    retain(&mut owners, &black);
                    layout
                        .samples
                        .push(r::resource(&black, [1, 1], 6, 1, F::Rgba16Float));
                }
            }
            if let Some(dfg) = plan
                .active
                .iter()
                .flatten()
                .next()
                .map(|a| &a.version.dfg)
                .or_else(|| self.dfg.as_ref().filter(|d| d.completion.is_ready()))
            {
                retain(&mut owners, &dfg.binding.lease);
                layout.samples.push(r::resource(
                    &dfg.binding.lease,
                    [super::super::layout::DFG_SIZE; 2],
                    1,
                    1,
                    F::Rgba16Float,
                ));
            }
        }
        Ok((Arc::new(layout), owners))
    }
    fn future_probe_black(
        &self,
        environment: &EnvironmentFramePlan,
    ) -> Result<ResourceLease, CanvasRenderError> {
        if let Some(bank) = &self.bank {
            return Ok(bank.black.lease.clone());
        }
        let bank = match &environment.action {
            PlanAction::Fallback { bank, .. } => bank.as_ref(),
            PlanAction::ReplaceHdr(n) => n.tickets.bank.as_ref(),
            PlanAction::Bounded(b) => b.bank.as_ref().or(match &b.action {
                super::super::streaming::CandidateAction::Install(new) => new.tickets.bank.as_ref(),
                _ => None,
            }),
            _ => None,
        };
        bank.map(|b| b.black.clone())
            .ok_or(CanvasRenderError::InvalidEnvironment {
                reason: "Probe缺同一次原环境bank准入",
            })
    }
}
