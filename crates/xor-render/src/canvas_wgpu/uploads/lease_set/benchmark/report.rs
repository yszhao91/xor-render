//! 只输出实际样本与程序元数据；capacity 和类型尺寸不是物理分配字节。

use super::measure::Sample;
use crate::canvas_wgpu::resource_budget::{AllocationIdentity, ResourceLease};
use serde_json::{Value, json};
use std::{env, process::Command};

pub(super) fn metadata() -> Value {
    let executable = env::current_exe().unwrap();
    let rustc =
        Command::new(env::var_os("XOR_LEASE_BENCH_RUSTC").unwrap_or_else(|| "rustc".into()))
            .arg("-vV")
            .output()
            .expect("必须采集实际 rustc 元数据");
    assert!(rustc.status.success());
    let rustc = String::from_utf8(rustc.stdout).unwrap();
    // 路径通过子进程环境传递，不拼接为 PowerShell 代码或 shell 参数。
    let host = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command",
            "@{program_sha256=(Get-FileHash -LiteralPath $env:XOR_LEASE_BENCH_EXE_TO_HASH -Algorithm SHA256).Hash.ToLowerInvariant(); os_runtime=[System.Environment]::OSVersion.VersionString; utc=[DateTime]::UtcNow.ToString('o')} | ConvertTo-Json -Compress"])
        .env("XOR_LEASE_BENCH_EXE_TO_HASH", &executable)
        .output().expect("本专项使用 Windows 实际程序哈希仪表");
    assert!(host.status.success(), "程序哈希必须实际采集成功");
    let host: Value = serde_json::from_slice(&host.stdout).unwrap();
    let hash = host["program_sha256"].as_str().unwrap();
    assert!(hash.len() == 64 && hash.bytes().all(|v| v.is_ascii_hexdigit()));
    json!({
        "program": executable, "program_sha256": hash, "rustc_verbose_runtime": rustc,
        "cpu": env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_| "unavailable".to_string()),
        "logical_processors": std::thread::available_parallelism().unwrap().get(),
        "os": env::consts::OS, "architecture": env::consts::ARCH,
        "os_runtime": host["os_runtime"], "utc_started": host["utc"],
        "debug_assertions": cfg!(debug_assertions),
        "allocation_identity_size": std::mem::size_of::<AllocationIdentity>(),
        "slot_size": std::mem::size_of::<super::super::state::Slot>(),
        "lease_size": std::mem::size_of::<ResourceLease>(),
        "physical_allocation_bytes": null, "allocation_count": null,
        "memory_note": "Map/Vec capacity 与 size_of 是 CPU 布局观察，不等于分配器实际字节或 VRAM",
        "baseline_source_sha256": "5c24ab3b1386e9cac617944570fef2a21974d0aaeaa050cb505d8b85475760bc",
        "gpu_measured": false, "stage": "真实 ResourceLease 的 CPU 消融，不含 GPU 命令编码",
    })
}

fn stats(values: Vec<f64>) -> Value {
    let mut sorted = values;
    sorted.sort_by(f64::total_cmp);
    let count = sorted.len();
    let median = if count.is_multiple_of(2) {
        (sorted[count / 2 - 1] + sorted[count / 2]) * 0.5
    } else {
        sorted[count / 2]
    };
    json!({ "median": median, "p95": sorted[(count * 95).div_ceil(100) - 1], "min": sorted[0], "max": sorted[count - 1] })
}

pub(super) fn samples(samples: &[Sample], events: usize) -> Value {
    let normalized = |field: fn(&Sample) -> u64| {
        samples
            .iter()
            .map(|s| field(s) as f64 / s.iterations as f64)
            .collect::<Vec<_>>()
    };
    let raw: Vec<_> = samples
        .iter()
        .map(|s| {
            json!({
                "iterations": s.iterations, "registration_ns": s.registration_ns,
                "finish_ns": s.finish_ns, "owner_drop_ns": s.owner_drop_ns, "total_ns": s.total_ns,
                "index_capacity": s.index_capacity, "cached_capacity": s.cached_capacity,
                "copies_capacity": s.copies_capacity, "reads_capacity": s.reads_capacity,
            })
        })
        .collect();
    let total = normalized(|s| s.total_ns);
    let per_event = if events == 0 {
        Value::Null
    } else {
        stats(total.iter().map(|n| n / events as f64).collect())
    };
    json!({
        "sample_count": samples.len(), "ns_per_frame_total": stats(total),
        "ns_per_frame_registration": stats(normalized(|s| s.registration_ns)),
        "ns_per_frame_finish": stats(normalized(|s| s.finish_ns)),
        "ns_per_frame_owner_drop": stats(normalized(|s| s.owner_drop_ns)),
        "ns_per_retention_total": per_event, "raw_batches": raw,
        "p95_note": "每个批次归一到单次帧登记；不是单个 retain 调用的尾延迟",
    })
}
