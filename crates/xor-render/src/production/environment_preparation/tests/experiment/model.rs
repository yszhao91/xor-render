use super::super::super::{EnvironmentPreparationService, EnvironmentPreparationTimings};
use web_time::Instant;

pub(super) fn micros(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1e6
}

#[derive(serde::Serialize)]
pub(super) struct Observation {
    pub case: String,
    pub variant: &'static str,
    pub revision: u64,
    pub warmup: bool,
    pub block: u32,
    pub slot: u32,
    pub total_us: f64,
    pub request_us: f64,
    pub pump_us: Vec<f64>,
    pub stable_pump_us: Vec<f64>,
    pub retirement_pump_us: Vec<f64>,
    pub retirement_us: f64,
    pub decode_us: f64,
    pub ctor_us: f64,
    pub worker: Option<serde_json::Value>,
    pub before: Option<serde_json::Value>,
    pub ready: Option<serde_json::Value>,
    pub stable_before: Option<serde_json::Value>,
    pub stable_after: Option<serde_json::Value>,
    pub retired: Option<serde_json::Value>,
    pub observed_live_peak_bytes: u64,
    pub resident_ticket_bytes: Option<u64>,
    pub preparation_ticket_bytes: Option<u64>,
    pub header_allowance_bytes: Option<u64>,
    pub identity_capacity_bytes: Option<u64>,
    pub equivalent: bool,
    pub error: Option<String>,
}
impl Observation {
    pub(super) fn new(variant: &'static str, revision: u64) -> Self {
        Self {
            case: String::new(),
            variant,
            revision,
            warmup: false,
            block: 0,
            slot: 0,
            total_us: 0.0,
            request_us: 0.0,
            pump_us: Vec::new(),
            stable_pump_us: Vec::new(),
            retirement_pump_us: Vec::new(),
            retirement_us: 0.0,
            decode_us: 0.0,
            ctor_us: 0.0,
            worker: None,
            before: None,
            ready: None,
            stable_before: None,
            stable_after: None,
            retired: None,
            observed_live_peak_bytes: 0,
            resident_ticket_bytes: None,
            preparation_ticket_bytes: None,
            header_allowance_bytes: None,
            identity_capacity_bytes: None,
            equivalent: false,
            error: None,
        }
    }
}
pub(super) fn timings(t: &EnvironmentPreparationTimings) -> serde_json::Value {
    serde_json::json!({"worker_thread_id":t.worker_thread_id,"attempt":t.attempt,
        "queue_us":t.queue_us,"probe_us":t.probe_us,"decode_us":t.decode_us,"ctor_us":t.ctor_us,
        "worker_total_us":t.worker_total_us,"request_to_ready_us":t.request_to_ready_us,
        "poll_delay_us":t.poll_delay_us,"cancel_to_exit_us":t.cancel_to_exit_us})
}
pub(super) fn diagnostics(service: &EnvironmentPreparationService) -> serde_json::Value {
    let d = service.diagnostics();
    serde_json::json!({"heavy":d.heavy_pending,"queued":d.queued_pending,"result":d.result_pending,
        "retirement":d.retirement_pending,"control_bytes":d.control_live_bytes,"control_owners":d.control_owner_count,
        "live_bytes":d.tracked_live_bytes,"retired_bytes":d.tracked_retired_bytes,
        "sources":d.tracked_source_count,"registry_available":d.registry_observation_available,
        "budget_bytes":d.budget_bytes,"submitted":d.submitted_jobs,"completed":d.completed_jobs,
        "cancelled":d.cancelled_jobs,"rejected":d.rejected_requests})
}
