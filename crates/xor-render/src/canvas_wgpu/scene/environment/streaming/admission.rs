//! 候选的内在容量硬拒绝与在途owner暂占分开；延期不能阻断旧B继续完成。
use super::super::{
    layout::{BANK_BYTES, capacity_overflow},
    plan::NewHdrPlan,
    state::EnvironmentState,
    tickets::HdrTickets,
};
use crate::{
    canvas_wgpu::CanvasRenderError,
    production::{EnvironmentDeferReason, EnvironmentParameters, RenderEnvironmentAsset},
};

pub(super) enum CandidateAdmission {
    Install {
        plan: Box<NewHdrPlan>,
        capacity: u64,
        minimum: u64,
        descriptor: std::sync::Arc<super::request::RequestDescriptor>,
    },
    Deferred {
        reason: EnvironmentDeferReason,
        minimum: u64,
        descriptor: std::sync::Arc<super::request::RequestDescriptor>,
    },
}

impl EnvironmentState {
    pub(super) fn active_capacity(&self) -> u64 {
        let mut bytes = self.bank.as_ref().map_or(0, |bank| {
            bank.black.lease.bytes() + bank.zero_dfg.lease.bytes() + bank.params.lease.bytes()
        });
        if let Some(active) = &self.hdr {
            bytes += active.version.diffuse.lease.bytes()
                + active.version.prefilter.lease.bytes()
                + active.version.params.lease.bytes()
                + active.version.dfg.binding.lease.bytes();
        } else if let Some(dfg) = &self.dfg {
            bytes += dfg.binding.lease.bytes();
        }
        bytes
    }

    pub(super) fn admit_candidate(
        &self,
        asset: &RenderEnvironmentAsset,
        parameters: EnvironmentParameters,
        bank_parameters: EnvironmentParameters,
        source_journal: bool,
    ) -> Result<CandidateAdmission, CanvasRenderError> {
        let existing_dfg = self
            .dfg
            .as_ref()
            .filter(|dfg| dfg.completion.is_ready())
            .cloned();
        let descriptor = self.request_descriptor(asset, existing_dfg.is_none())?;
        let layout = &descriptor.layout;
        let recipes = &descriptor.recipes;
        let capacity = [
            layout.panorama_bytes,
            layout.source_cube_bytes,
            layout.projection_radiance_bytes,
            layout.projection_directions_bytes,
            layout.diffuse_bytes,
            layout.prefilter_bytes,
            64,
            recipes.slab.bytes,
            if existing_dfg.is_none() {
                layout.dfg_bytes
            } else {
                0
            },
            if self.bank.is_none() { BANK_BYTES } else { 0 },
        ]
        .into_iter()
        .try_fold(0_u64, |sum, value| {
            sum.checked_add(value).ok_or_else(capacity_overflow)
        })?;
        let minimum = self
            .active_capacity()
            .checked_add(capacity)
            .ok_or_else(capacity_overflow)?;
        if minimum > self.budget.limit_bytes() {
            return Err(CanvasRenderError::GpuResourceBudgetExceeded {
                resource: "环境照明资源",
                requested_bytes: capacity,
                reserved_bytes: self.active_capacity(),
                max_bytes: self.budget.limit_bytes(),
            });
        }
        if source_journal {
            return Ok(CandidateAdmission::Deferred {
                reason: EnvironmentDeferReason::SourceCopyInFlight,
                minimum,
                descriptor,
            });
        }
        let version_id = self.planned_version()?;
        match HdrTickets::plan(
            &self.budget,
            layout,
            recipes.slab.bytes,
            self.bank.is_none(),
            existing_dfg.is_none(),
        ) {
            Ok((tickets, bytes)) => Ok(CandidateAdmission::Install {
                plan: Box::new(NewHdrPlan {
                    asset: asset.clone(),
                    layout: layout.clone(),
                    recipes: recipes.clone(),
                    tickets,
                    existing_dfg,
                    parameters,
                    initial_bank_parameters: bank_parameters,
                    version_id,
                }),
                capacity: bytes,
                minimum,
                descriptor,
            }),
            Err(CanvasRenderError::GpuResourceBudgetExceeded { .. }) => {
                Ok(CandidateAdmission::Deferred {
                    reason: if self.stream.candidate.is_some() {
                        EnvironmentDeferReason::ResidentLive
                    } else {
                        EnvironmentDeferReason::ExternalOwners
                    },
                    minimum,
                    descriptor,
                })
            }
            Err(error) => Err(error),
        }
    }
}
