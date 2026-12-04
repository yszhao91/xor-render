//! 同冻结真实HDR的同步生产链/共享worker ABBA；服务响应不等同原生事件响应。
mod asynchronous;
mod input;
mod model;

use super::super::*;
use model::{micros, Observation};
use std::{fs::OpenOptions, sync::Arc};
use web_time::Instant;
use xor_asset::{EnvironmentImportContext, EnvironmentImportSettings, EnvironmentImporter};
use xor_job::JobSystem;

fn synchronous(source: &input::Source, revision: u64) -> Observation {
    let started = Instant::now();
    let mut row = Observation::new("sync", revision);
    let loaded = EnvironmentImporter::load_payload(
        &source.path,
        &EnvironmentImportSettings::default(),
        &EnvironmentImportContext::default(),
    );
    row.decode_us = micros(started);
    let result = loaded.map_err(|e| e.to_string()).and_then(|payload| {
        let ctor = Instant::now();
        let asset = crate::production::RenderEnvironmentAsset::from_payload(
            "async-bench",
            "lighting",
            revision,
            payload,
        )
        .map_err(|e| e.to_string());
        row.ctor_us = micros(ctor);
        asset
    });
    row.total_us = micros(started);
    match result {
        Ok(asset) => row.equivalent = input::equivalent(&asset, &source.expected),
        Err(error) => row.error = Some(error),
    }
    row
}

#[test]
#[ignore = "实际CPU Release响应性ABBA，需固定输入/程序身份及独立证据目录"]
fn hdr_async_preparation_response_abba_release() {
    if cfg!(debug_assertions) {
        panic!("响应性必须运行冻结Release");
    }
    let out =
        std::path::PathBuf::from(std::env::var_os("XOR_RENDER_EVIDENCE_DIR").expect("需证据目录"));
    let pool = Arc::new(JobSystem::new(2));
    let mut service =
        EnvironmentPreparationService::new(pool.clone(), EnvironmentPreparationConfig::default())
            .unwrap();
    let mut observations = Vec::new();
    let mut inputs = Vec::new();
    let mut errors = Vec::new();
    let mut revision = 1;
    for maximum in [false, true] {
        let source = match input::prepare(maximum) {
            Ok(source) => source,
            Err(error) => {
                errors.push(error);
                break;
            }
        };
        inputs.push(source.identity());
        for block in 0..18 {
            for (slot, candidate) in [false, true, true, false].into_iter().enumerate() {
                let mut row = if candidate {
                    asynchronous::observe(&mut service, &source, revision)
                } else {
                    synchronous(&source, revision)
                };
                row.case = source.case().into();
                row.warmup = block < 2;
                row.block = block;
                row.slot = slot as u32;
                observations.push(row);
                revision += 1;
            }
        }
        if !source.verify_file() {
            errors.push(format!("{}测量后固定文件改变", source.case()));
        }
    }
    service.close();
    let drain_started = Instant::now();
    while service.is_pending() || service.diagnostics().tracked_source_count != 0 {
        drop(service.pump());
        if drain_started.elapsed().as_secs() >= 60 {
            errors.push("真实退休60s超时".into());
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let diagnostics = model::diagnostics(&service);
    let passed = errors.is_empty()
        && observations.len() == 144
        && observations
            .iter()
            .all(|r| r.error.is_none() && r.equivalent);
    let report = serde_json::json!({
        "schema":"E40_RESPONSE_R1", "protocol":"e40-response-protocol-r1.md",
        "main_thread":format!("{:?}", std::thread::current().id()),
        "workers":2, "sleep_ms":1, "inputs":inputs,
        "observations":observations, "drained":diagnostics, "errors":errors,
        "wall_not_cpu_cycles":true, "host_not_rss":true,
        "native_event_response_measured":false, "correctness_passed":passed,
    });
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("e40-response-raw-r1.json"))
        .unwrap();
    serde_json::to_writer_pretty(&mut file, &report).unwrap();
    if !service.is_pending() && service.diagnostics().tracked_source_count == 0 {
        pool.wait_all();
    }
    assert!(passed, "测量失败已保留全部观察");
}
