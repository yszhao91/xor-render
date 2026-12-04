//! desired、已接入candidate与实际active分别报告；空帧清事件但保真实进度。
use super::super::{state::EnvironmentState, types::EnvironmentSourceIdentity};
use crate::production::{
    EnvironmentRequestStatus, EnvironmentSourceDiagnostics, EnvironmentUpdateDiagnostics,
    EnvironmentUpdatePolicy,
};
use std::sync::atomic::Ordering;

fn source(value: &EnvironmentSourceIdentity) -> EnvironmentSourceDiagnostics {
    EnvironmentSourceDiagnostics {
        namespace: value.key.namespace.clone(),
        key: value.key.key.clone(),
        revision: value.revision,
        content_id: value.content_id,
    }
}

impl EnvironmentState {
    pub(in crate::canvas_wgpu) fn source_request_accepted(&self) -> bool {
        if self.update_policy == EnvironmentUpdatePolicy::Immediate {
            return true;
        }
        if self.stream.defer_reason.is_some() {
            return false;
        }
        self.stream.desired.as_ref().is_none_or(|desired| {
            self.hdr
                .as_ref()
                .is_some_and(|value| value.version.source == *desired)
                || self
                    .stream
                    .candidate
                    .as_ref()
                    .is_some_and(|value| value.current.version.source == *desired)
        })
    }

    pub(in crate::canvas_wgpu) fn update_pending(&self) -> bool {
        self.sheen_update_pending()
            || (self.update_policy == EnvironmentUpdatePolicy::Bounded
                && (self
                    .stream
                    .active_parameter_receipt
                    .as_ref()
                    .is_some_and(|receipt| !receipt.is_completed())
                    || self.stream.desired.as_ref().is_some_and(|desired| {
                        self.hdr
                            .as_ref()
                            .is_none_or(|value| value.version.source != *desired)
                    })))
    }

    pub(in crate::canvas_wgpu::scene::environment) fn bounded_diagnostics(
        &self,
        recorded: bool,
    ) -> EnvironmentUpdateDiagnostics {
        let mut stats = EnvironmentUpdateDiagnostics {
            desired: self.stream.desired.as_ref().map(source),
            active: self.hdr.as_ref().map(|value| source(&value.version.source)),
            candidate: self
                .stream
                .candidate
                .as_ref()
                .map(|value| source(&value.current.version.source)),
            request_status: if self.stream.defer_reason.is_some() {
                EnvironmentRequestStatus::Deferred
            } else if self.update_pending() {
                EnvironmentRequestStatus::Pending
            } else {
                EnvironmentRequestStatus::Active
            },
            defer_reason: self.stream.defer_reason,
            device_epoch: self.stream.device_epoch,
            generation: self
                .stream
                .candidate
                .as_ref()
                .map_or(self.version_id, |value| value.current.version.version_id),
            batch_id: self.stream.last_batch,
            minimum_required_bytes: self.stream.minimum_required,
            live_capacity_bytes: self.budget.used_bytes(),
            budget_bytes: self.budget.limit_bytes(),
            source_new_bytes: if recorded {
                self.last.source_uploaded_bytes
            } else {
                0
            },
            source_replayed_bytes: self.stream.replay.source_bytes,
            parameters_new_bytes: if recorded {
                self.last.params_uploaded_bytes
            } else {
                0
            },
            parameters_replayed_bytes: self.stream.replay.parameters_bytes,
            ..Default::default()
        };
        if let Some(candidate) = &self.stream.candidate {
            let progress = candidate.progress();
            stats.completed_source_rows = progress.source_rows_completed;
            stats.total_source_rows = candidate.current.version.layout.source_extent[1];
            stats.completed_recipes = progress.recipe_prefix_completed as u32;
            stats.total_recipes = candidate.total_recipes as u32;
            stats.batch_pending = progress.batch_pending;
        }
        stats
    }

    pub(in crate::canvas_wgpu::scene::environment) fn bounded_repeated_cooks(&self) -> u64 {
        self.stream.repeated_cooks.load(Ordering::Relaxed)
    }
}
