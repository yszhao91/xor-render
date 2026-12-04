use super::{
    input,
    model::{self, micros, Observation},
};
use crate::production::{
    EnvironmentAssetKey, EnvironmentPreparationPoll, EnvironmentPreparationService,
    EnvironmentPrepareRequest,
};
use web_time::{Duration, Instant};

pub(super) fn observe(
    service: &mut EnvironmentPreparationService,
    source: &input::Source,
    revision: u64,
) -> Observation {
    let mut row = Observation::new("async", revision);
    row.before = Some(model::diagnostics(service));
    let request = EnvironmentPrepareRequest::new(
        EnvironmentAssetKey {
            namespace: "async-bench".into(),
            key: "lighting".into(),
        },
        revision,
        source.path.clone(),
    );
    let h = request.context.header_allowance_bytes().unwrap();
    let k = super::super::super::memory::HostMemory::identity_bytes(&request.asset_key).unwrap();
    row.header_allowance_bytes = Some(h);
    row.identity_capacity_bytes = Some(k);
    row.preparation_ticket_bytes = Some(
        super::super::super::memory::HostMemory::preparation_bytes(
            u64::from(source.expected.width()) * u64::from(source.expected.height()),
            source.bytes(),
            h,
            k,
        )
        .unwrap(),
    ); // 仅测量仪表：宿主生产request本身不读metadata或像素。
    let started = Instant::now();
    let result = service.request(request);
    row.request_us = micros(started);
    let handle = match result {
        Ok(handle) => handle,
        Err(error) => {
            row.error = Some(error.to_string());
            return row;
        }
    };
    let mut prepared = None;
    while row.pump_us.len() < 65536 && started.elapsed() < Duration::from_secs(60) {
        let pump_started = Instant::now();
        let event = service.pump();
        row.pump_us.push(micros(pump_started));
        row.observed_live_peak_bytes = row
            .observed_live_peak_bytes
            .max(service.diagnostics().tracked_live_bytes);
        match event {
            EnvironmentPreparationPoll::Prepared(result) => {
                prepared = Some(result);
                break;
            }
            EnvironmentPreparationPoll::Failed { error, .. } => {
                row.error = Some(error.to_string());
                break;
            }
            EnvironmentPreparationPoll::Deferred { reason, .. } => {
                row.error = Some(format!("未预期延期:{reason:?}"));
                break;
            }
            EnvironmentPreparationPoll::Cancelled { .. } => {
                row.error = Some("未预期取消".into());
                break;
            }
            _ => {}
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    row.total_us = micros(started);
    if let Some(result) = prepared {
        row.equivalent =
            service.is_latest(&result.handle) && input::equivalent(&result.asset, &source.expected);
        row.decode_us = result.timings.decode_us;
        row.ctor_us = result.timings.ctor_us;
        row.worker = Some(model::timings(&result.timings));
        row.resident_ticket_bytes = result.asset.host_capacity_bytes();
        row.ready = Some(model::diagnostics(service));
        let before = service.diagnostics();
        row.stable_before = Some(model::diagnostics(service));
        for _ in 0..32 {
            let pump_started = Instant::now();
            let event = service.pump();
            row.stable_pump_us.push(micros(pump_started));
            if !matches!(
                event,
                EnvironmentPreparationPoll::Idle | EnvironmentPreparationPoll::Busy
            ) {
                row.error = Some("稳定状态出现额外事件".into());
            }
        }
        let after = service.diagnostics();
        row.stable_after = Some(model::diagnostics(service));
        if before.submitted_jobs != after.submitted_jobs
            || before.completed_jobs != after.completed_jobs
            || before.tracked_live_bytes != after.tracked_live_bytes
            || before.control_live_bytes != after.control_live_bytes
            || after.heavy_pending
            || after.queued_pending
            || after.result_pending
            || after.retirement_pending
        {
            row.error = Some("稳定状态产生工作或账本变化".into());
        }
        drop(result);
    } else if row.error.is_none() {
        row.error = Some("实际worker超时".into());
    }
    drop(handle);
    let retirement_started = Instant::now();
    while retirement_started.elapsed() < Duration::from_secs(60) {
        let pump_started = Instant::now();
        drop(service.pump());
        row.retirement_pump_us.push(micros(pump_started));
        if !service.is_pending() && service.diagnostics().tracked_source_count == 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    row.retirement_us = micros(retirement_started);
    let d = service.diagnostics();
    row.retired = Some(model::diagnostics(service));
    if d.tracked_live_bytes != 65536 || d.tracked_source_count != 0 || service.is_pending() {
        row.error = Some("未真实退款/退休".into());
    }
    row
}
