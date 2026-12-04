//! 实际worker完整读取/解码/hash/half；只在这些原有有界调用之间合作取消。
use super::{
    error::{EnvironmentPreparationDeferReason, EnvironmentPreparationError},
    handle::RequestState,
    mailbox::{Mailbox, WorkerMessage, WorkerOutcome},
    memory::{HostMemory, HostMemoryError},
    reservation::HostReservation,
    retirement::OwnerSlot,
    status::EnvironmentPreparationStage as Stage,
    timings::EnvironmentPreparationTimings,
};
use crate::production::RenderEnvironmentAsset;
use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    sync::Arc,
};
use web_time::Instant;
use xor_asset::EnvironmentImporter;

pub(super) struct WorkerJob {
    pub request: Arc<RequestState>,
    pub mailbox: Arc<Mailbox>,
    pub memory: HostMemory,
    pub owner: Option<OwnerSlot>,
    pub reservation: Option<HostReservation>,
    pub enqueued: Instant,
}

impl xor_job::Job for WorkerJob {
    fn execute(&mut self) {
        let started = Instant::now();
        let attempt = self
            .request
            .attempts
            .fetch_update(
                std::sync::atomic::Ordering::AcqRel,
                std::sync::atomic::Ordering::Acquire,
                |value| Some(value.saturating_add(1)),
            )
            .expect("更新函数总是接受")
            .saturating_add(1);
        let mut timings = EnvironmentPreparationTimings {
            attempt,
            worker_thread_id: format!("{:?}", std::thread::current().id()),
            queue_us: self.enqueued.elapsed().as_secs_f64() * 1e6,
            ..Default::default()
        };
        let outcome = catch_unwind(AssertUnwindSafe(|| self.prepare(&mut timings))).unwrap_or(
            WorkerOutcome::Failed(EnvironmentPreparationError::WorkerPanicked),
        );
        let outcome = super::failure::bounded(outcome);
        // 失败/取消时也先退实际工作预留和空登记槽，消息不是抢先退款凭证。
        drop(self.reservation.take());
        drop(self.owner.take());
        let stage = match &outcome {
            WorkerOutcome::Prepared(_) => Stage::PreparedCpu,
            WorkerOutcome::Deferred { .. } => Stage::Deferred,
            WorkerOutcome::Failed(_) => Stage::Failed,
            WorkerOutcome::Cancelled => Stage::Cancelled,
        };
        self.request.stage.set(stage);
        timings.worker_total_us = started.elapsed().as_secs_f64() * 1e6;
        timings.request_to_ready_us = self.request.requested.elapsed().as_secs_f64() * 1e6;
        timings.cancel_to_exit_us = self.request.cancellation_elapsed_us();
        self.mailbox.publish(WorkerMessage {
            request: self.request.clone(),
            outcome,
            timings,
            ready_at: Instant::now(),
        });
    }
    fn name(&self) -> &str {
        "HDR CPU准备"
    }
}

impl WorkerJob {
    fn checkpoint(&self, stage: Stage) -> bool {
        if self.request.cancelled() {
            return false;
        }
        self.request.stage.set(stage);
        #[cfg(test)]
        super::tests::support::checkpoint(&self.request, stage);
        !self.request.cancelled()
    }

    fn prepare(&mut self, timings: &mut EnvironmentPreparationTimings) -> WorkerOutcome {
        if !self.checkpoint(Stage::Probe) {
            return WorkerOutcome::Cancelled;
        }
        let data = &self.request.data;
        let started = Instant::now();
        let probe = match EnvironmentImporter::probe(&data.path, &data.settings, &data.context) {
            Ok(probe) => probe,
            Err(error) => return WorkerOutcome::Failed(EnvironmentPreparationError::Import(error)),
        };
        timings.probe_us = started.elapsed().as_secs_f64() * 1e6;
        let pixels = u64::from(probe.width()) * u64::from(probe.height());
        let allowance = probe.header_allowance_bytes();
        let identity = match HostMemory::identity_bytes(&data.asset_key) {
            Ok(n) => n,
            Err(error) => return WorkerOutcome::Failed(super::memory_error::map(error)),
        };
        let peak =
            match HostMemory::preparation_bytes(pixels, probe.file_bytes(), allowance, identity) {
                Ok(n) => n,
                Err(error) => return WorkerOutcome::Failed(super::memory_error::map(error)),
            };
        let intrinsic = peak.checked_add(super::config::ENVIRONMENT_PREPARATION_CONTROL_BYTES);
        if intrinsic.is_none_or(|n| n > self.memory.limit_bytes()) {
            return WorkerOutcome::Failed(EnvironmentPreparationError::HostLimit {
                required_bytes: intrinsic.unwrap_or(u64::MAX),
                limit_bytes: self.memory.limit_bytes(),
            });
        }
        if self.request.cancelled() {
            return WorkerOutcome::Cancelled;
        }
        debug_assert!(self.reservation.as_ref().expect("初始头预留存在").bytes() <= peak);
        if let Err(error) = self
            .reservation
            .as_mut()
            .expect("heavy持初始头预留")
            .grow_to(peak)
        {
            return match error {
                HostMemoryError::BudgetExceeded { .. } => WorkerOutcome::Deferred {
                    reason: EnvironmentPreparationDeferReason::CpuResident,
                    required: peak,
                },
                other => WorkerOutcome::Failed(super::memory_error::map(other)),
            };
        }
        if !self.checkpoint(Stage::FileReadAndDecode) {
            return WorkerOutcome::Cancelled;
        }
        let started = Instant::now();
        let payload =
            match EnvironmentImporter::load_probed_payload(probe, &data.settings, &data.context) {
                Ok(payload) => payload,
                Err(error) => {
                    return WorkerOutcome::Failed(EnvironmentPreparationError::Import(error));
                }
            };
        timings.decode_us = started.elapsed().as_secs_f64() * 1e6;
        if !self.checkpoint(Stage::AssetPreparation) {
            return WorkerOutcome::Cancelled;
        }
        let started = Instant::now();
        let asset = match RenderEnvironmentAsset::from_payload(
            data.asset_key.namespace.clone(),
            data.asset_key.key.clone(),
            data.revision,
            payload,
        ) {
            Ok(asset) => asset,
            Err(error) => return WorkerOutcome::Failed(EnvironmentPreparationError::Asset(error)),
        };
        timings.ctor_us = started.elapsed().as_secs_f64() * 1e6;
        if self.request.cancelled() {
            return WorkerOutcome::Cancelled;
        }
        let resident = match HostMemory::resident_bytes(pixels, allowance, identity) {
            Ok(n) => n,
            Err(error) => return WorkerOutcome::Failed(super::memory_error::map(error)),
        };
        // load_probed及ctor返回后，文件、probe、decode/pack工作Vec已真实退出。
        let owner = self.owner.take().expect("heavy先持有源登记槽");
        let reservation = self.reservation.take().expect("heavy持完整工作包络");
        match owner.finish(asset, reservation, resident) {
            Ok(asset) if !self.request.cancelled() => WorkerOutcome::Prepared(asset),
            Ok(_) => WorkerOutcome::Cancelled,
            Err(error) => WorkerOutcome::Failed(super::memory_error::map(error)),
        }
    }
}
