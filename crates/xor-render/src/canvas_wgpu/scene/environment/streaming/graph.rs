//! 只映射获准批次的真实访问值；candidate与active身份分开，未完成输出不接FS。
mod projection;
use super::super::state::EnvironmentState;
use super::{
    access::{AccessRole, InitializationProof, ResourceAccess},
    types::BatchRange,
};
use crate::production::{
    EnvironmentBatchGraphPlan, EnvironmentBatchScope, EnvironmentBatchTiming,
    EnvironmentGraphAccess, EnvironmentGraphRole, EnvironmentInitializationProof,
    EnvironmentUpdatePolicy,
};

fn access(value: &ResourceAccess) -> EnvironmentGraphAccess {
    let role = match value.role {
        AccessRole::Panorama => EnvironmentGraphRole::Panorama,
        AccessRole::SourceCube => EnvironmentGraphRole::SourceCube,
        AccessRole::ProjectionRadiance => EnvironmentGraphRole::ProjectionRadiance,
        AccessRole::ProjectionDirections => EnvironmentGraphRole::ProjectionDirections,
        AccessRole::Diffuse => EnvironmentGraphRole::Diffuse,
        AccessRole::Prefilter => EnvironmentGraphRole::Prefilter,
        AccessRole::Dfg => EnvironmentGraphRole::Dfg,
        AccessRole::RecipeParameters => EnvironmentGraphRole::RecipeParameters,
    };
    let initialized_by = value.initialized_by.map(|proof| match proof {
        InitializationProof::CompletedPrefix => EnvironmentInitializationProof::CompletedPrefix,
        InitializationProof::EarlierInBatch => EnvironmentInitializationProof::EarlierInBatch,
        InitializationProof::MappedAtCreation => EnvironmentInitializationProof::MappedAtCreation,
    });
    EnvironmentGraphAccess {
        role,
        recipe_index: value.recipe_index,
        mip: value.mip,
        face: value.face,
        origin: value.origin,
        extent: value.extent,
        mode: value.mode,
        initialized_by,
    }
}

impl EnvironmentState {
    pub(in crate::canvas_wgpu) fn batch_timing_context(&self) -> Option<EnvironmentBatchTiming> {
        self.scheduled_range
            .as_ref()
            .map(|range| EnvironmentBatchTiming {
                device_epoch: range.device_epoch,
                generation: range.version.version_id,
                batch_id: range.batch_id,
                recipe_start: range.start as u32,
                recipe_end: range.end as u32,
            })
    }

    pub(in crate::canvas_wgpu) fn graph_batch_plan(&self) -> Option<EnvironmentBatchGraphPlan> {
        if self.update_policy != EnvironmentUpdatePolicy::Bounded
            || !self.capabilities.sampling_supported
        {
            return None;
        }
        let mut plan = EnvironmentBatchGraphPlan {
            device_epoch: self.stream.device_epoch,
            active_version_id: self
                .hdr
                .as_ref()
                .map_or(0, |value| value.version.version_id),
            active_parameters_allocation_id: self
                .hdr
                .as_ref()
                .map(|value| value.version.params.lease.id())
                .or_else(|| self.bank.as_ref().map(|bank| bank.params.lease.id())),
            candidate_generation: 0,
            batch_id: 0,
            scope: EnvironmentBatchScope::Idle,
            accesses: Vec::new(),
        };
        if let Some((values, range, generation)) = &self.stream.graph {
            plan.candidate_generation = *generation;
            plan.batch_id = self.stream.last_batch;
            plan.scope = match range {
                BatchRange::SourceRows { .. } => EnvironmentBatchScope::SourceCopy,
                BatchRange::Recipes { .. } => EnvironmentBatchScope::Cook,
            };
            plan.accesses = values.accesses.iter().map(access).collect();
        }
        Some(plan)
    }
}
