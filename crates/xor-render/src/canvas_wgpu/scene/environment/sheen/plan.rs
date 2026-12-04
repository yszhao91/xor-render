//! 计划只接受原将显示的Ready HDR；源变更/分帧待完成不会采旧Sheen拼新HDR。
use super::super::{
    budget::admit,
    cache::HdrVersion,
    layout::texture_bytes,
    plan::{EnvironmentFramePlan, PlanAction},
    state::EnvironmentState,
    streaming::CandidateAction,
};
use super::{
    owner::{SheenEnergy, SheenScratch},
    recipes::{CUBE_MIPS, CUBE_SIZE, ENERGY_SIZE, SheenRecipes},
};
use crate::canvas_wgpu::{CanvasRenderError, resource_budget::ResourceLease};
use std::sync::Arc;

pub(in crate::canvas_wgpu) struct SheenEnvironmentPlan {
    pub(super) action: Action,
    pub(super) range: [usize; 2],
}
pub(super) enum Action {
    Idle,
    EnergyNew(Box<super::energy::NewEnergyPlan>),
    EnergyReuse(Arc<super::energy::EnergyScratch>),
    Reuse(Option<Arc<SheenScratch>>),
    New(Box<NewPlan>),
}
pub(super) struct NewPlan {
    pub source: Arc<HdrVersion>,
    pub recipes: SheenRecipes,
    pub cube: ResourceLease,
    pub energy: Option<ResourceLease>,
    pub shared_energy: Option<Arc<SheenEnergy>>,
    pub slab: ResourceLease,
}

impl EnvironmentState {
    pub(in crate::canvas_wgpu) fn plan_sheen_environment(
        &self,
        plan: &EnvironmentFramePlan,
        demand: bool,
        has_views: bool,
    ) -> Result<SheenEnvironmentPlan, CanvasRenderError> {
        let idle = || SheenEnvironmentPlan {
            action: Action::Idle,
            range: [0, 0],
        };
        // 原HDR当帧Compute优先；不能将原4M工作与Charlie4M分别获准后暗加为8M。
        if !demand || !has_views || plan.evaluation_count != 0 {
            return Ok(idle());
        }
        // E是Direct层的基本数据，不依赖HDR/Cube；同帧HDR Compute仍优先让出总quota。
        if !self
            .sheen
            .energy
            .as_ref()
            .is_some_and(|e| e.completion.is_ready())
        {
            return self.plan_sheen_energy();
        }
        let source = match &plan.action {
            PlanAction::ReuseHdr { version, .. } => Some(version),
            PlanAction::BoundedIdle { .. } => self.hdr.as_ref().map(|h| &h.version),
            PlanAction::Bounded(b)
                if b.has_views && b.mode == crate::canvas_scene::EnvironmentMode::HdrIbl =>
            {
                if matches!(&b.action, CandidateAction::Promote) {
                    self.stream.candidate.as_ref().map(|c| &c.current.version)
                } else {
                    self.hdr
                        .as_ref()
                        .map(|h| &h.version)
                        .filter(|v| b.desired.as_ref() == Some(&v.source))
                }
            }
            _ => None,
        };
        let Some(source) =
            source.filter(|v| v.completion.is_ready() && v.dfg.completion.is_ready())
        else {
            return Ok(idle());
        };
        if let Some(current) = &self.sheen.current {
            if current.version.source_version == source.version_id
                && current.version.source == source.source
            {
                let scratch = (!current.version.completion.is_ready())
                    .then(|| current.scratch.clone())
                    .flatten();
                let range = scratch
                    .as_ref()
                    .map(|s| {
                        super::batch::range(
                            &s.recipes,
                            current.completed_prefix,
                            self.update_policy,
                            self.max_evaluations,
                        )
                    })
                    .transpose()?
                    .unwrap_or([0, 0]);
                return Ok(SheenEnvironmentPlan {
                    action: Action::Reuse(scratch),
                    range,
                });
            }
        }
        let shared_energy = self
            .sheen
            .energy
            .as_ref()
            .filter(|e| e.completion.is_ready())
            .cloned();
        let recipes = SheenRecipes::new(
            &self.capabilities,
            [
                source.layout.source_cube_size,
                source.layout.source_mip_count,
            ],
            shared_energy.is_none(),
            self.max_evaluations,
        )?;
        let range = super::batch::range(&recipes, 0, self.update_policy, self.max_evaluations)?;
        let mut capacities = vec![texture_bytes([CUBE_SIZE; 2], 6, CUBE_MIPS)?];
        if shared_energy.is_none() {
            capacities.push(texture_bytes([ENERGY_SIZE; 2], 1, 1)?);
        }
        capacities.push(recipes.slab.bytes);
        let mut leases = admit(&self.budget, &capacities)?.into_iter();
        Ok(SheenEnvironmentPlan {
            action: Action::New(Box::new(NewPlan {
                source: source.clone(),
                recipes,
                cube: leases.next().expect("整批cube凭证"),
                energy: shared_energy
                    .is_none()
                    .then(|| leases.next().expect("整批E凭证")),
                shared_energy,
                slab: leases.next().expect("整批slab凭证"),
            })),
            range,
        })
    }
}

impl SheenEnvironmentPlan {
    pub(in crate::canvas_wgpu) fn new_capacity_bytes(&self) -> u64 {
        match &self.action {
            Action::EnergyNew(n) => n.energy.bytes() + n.slab.bytes(),
            Action::New(n) => {
                n.cube.bytes() + n.energy.as_ref().map_or(0, |e| e.bytes()) + n.slab.bytes()
            }
            _ => 0,
        }
    }
    pub(in crate::canvas_wgpu) fn evaluation_count(&self) -> u64 {
        let rows = match &self.action {
            Action::EnergyNew(n) => Some(&n.recipes.rows),
            Action::EnergyReuse(s) => Some(&s.recipes.rows),
            Action::New(n) => Some(&n.recipes.rows),
            Action::Reuse(Some(s)) => Some(&s.recipes.rows),
            _ => None,
        };
        rows.map_or(0, |rows| {
            rows[self.range[0]..self.range[1]]
                .iter()
                .map(|r| r.evaluations)
                .sum()
        })
    }
    pub(in crate::canvas_wgpu) fn recipe_count(&self) -> u32 {
        (self.range[1] - self.range[0]) as u32
    }
    pub(in crate::canvas_wgpu) fn cook_required(&self) -> bool {
        self.recipe_count() > 0
    }
}
