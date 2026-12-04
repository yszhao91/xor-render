//! 保存作者/发射源与实际设备/原始整数，不把本专项报告成生产Host或CTS证据。
use super::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs::OpenOptions, io::Write, path::PathBuf};
use xor_gpu::GpuContext;

pub(super) fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn save(path: PathBuf, bytes: &[u8]) {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap_or_else(|error| panic!("不得覆盖或漏存GPU原件 {}: {error}", path.display()));
    file.write_all(bytes).unwrap();
}
fn stem(language: &str) -> String {
    let prefix = std::env::var_os("XOR_MODULE_GPU_REPORT")
        .expect("实际GPU验收必须设置XOR_MODULE_GPU_REPORT原件前缀");
    format!("{}-{language}", PathBuf::from(prefix).display())
}
pub(super) fn sources(language: &str, author: &str, program: &CompiledShaderModule) {
    let stem = stem(language);
    save(format!("{stem}-author.txt").into(), author.as_bytes());
    save(
        format!("{stem}-emitted.wgsl").into(),
        program.source().as_bytes(),
    );
}
pub(super) fn case(language: &str, count: u32, gain: u32, result: &Value) {
    save(
        format!("{}-n{count}-gain{gain}.json", stem(language)).into(),
        serde_json::to_string_pretty(result).unwrap().as_bytes(),
    );
}
pub(super) fn write(
    language: &str,
    author: &str,
    program: &CompiledShaderModule,
    context: &Arc<GpuContext>,
    entry: &str,
    cases: Vec<Value>,
) {
    let stem = stem(language);
    let reflection = program.reflection();
    let entries: Vec<_> = reflection.entries.iter().map(|e| json!({
        "name": e.name, "stage": format!("{:?}",e.stage), "workgroup_size": e.workgroup_size,
        "workgroup_size_overridable": e.workgroup_size_overridable,
        "workgroup_storage_overridable": e.workgroup_storage_overridable,
        "uses": e.resources.iter().map(|r| json!({"resource_index":r.resource_index,
            "read":r.read,"write":r.write,"query":r.query,"atomic":r.atomic})).collect::<Vec<_>>(),
    })).collect();
    let limits = context.device().limits();
    let result = json!({
        "qualification": "仅语言编译产物实际GPU数值；生产Host/FrameGraph/Cook/CTS未验收",
        "language":language, "selected_entry":entry,
        "author_sha256":sha(author.as_bytes()), "emitted_sha256":sha(program.source().as_bytes()),
        "program_digest":program.digest(), "target_naga29_bits":program.target().naga29_bits(),
        "entries":entries, "resources_debug":format!("{:?}",reflection.resources),
        "overrides_debug":format!("{:?}",reflection.overrides),
        "adapter":format!("{:?}",context.adapter().get_info()),
        "requested_features":format!("{:?}",context.device().features()),
        "requested_limits":format!("{limits:?}"),
        "downlevel":format!("{:?}",context.downlevel_capabilities()),
        "created_compute_pipelines":2, "pipelines_after_release":0,"resource_bytes_after_release":0,
        "actual_compute_dispatches":cases.iter().map(|c|c["encoded_dispatches"].as_u64().unwrap()).sum::<u64>(),
        "zero_count_cases_without_dispatch":cases.iter().filter(|c|c["encoded_dispatches"]==0).count(), "cases":cases,
    });
    save(
        format!("{stem}.json").into(),
        serde_json::to_string_pretty(&result).unwrap().as_bytes(),
    );
}
