//! 原始浮点位/整数、资源资格和票据事实落盘；固定有限语言GPU合同而非Host验收。
use super::fixture::Owner;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs::OpenOptions, io::Write, path::PathBuf};
use xor_xsl::shader_module::CompiledShaderModule;

fn save(path: PathBuf, bytes: &[u8]) {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap_or_else(|error| panic!("不得覆盖或漏存原件 {}: {error}", path.display()));
    file.write_all(bytes).unwrap();
}
pub(super) fn write(
    kind: &str,
    language: &str,
    author: &str,
    program: &CompiledShaderModule,
    raw: &[u8],
    mut result: Value,
) {
    let prefix = std::env::var_os("XOR_RESOURCE_GPU_REPORT")
        .expect("必须设置XOR_RESOURCE_GPU_REPORT实际原件前缀");
    let stem = format!("{}-{kind}-{language}", PathBuf::from(prefix).display());
    save(format!("{stem}.raw").into(), raw);
    result["qualification"] =
        json!("仅两类作者语言产物真实GPU；不是生产Host/完整资源/CTS/发布验收");
    result["kind"] = json!(kind);
    result["language"] = json!(language);
    result["author_sha256"] = json!(format!("{:x}", Sha256::digest(author.as_bytes())));
    result["emitted_sha256"] = json!(format!("{:x}", Sha256::digest(program.source().as_bytes())));
    result["raw_sha256"] = json!(format!("{:x}", Sha256::digest(raw)));
    result["program_digest"] = json!(program.digest());
    result["target_naga29_bits"] = json!(program.target().naga29_bits());
    result["reflection"] = json!(format!("{:?}", program.reflection()));
    save(
        format!("{stem}.json").into(),
        serde_json::to_string_pretty(&result).unwrap().as_bytes(),
    );
}
pub(super) fn sources(kind: &str, language: &str, author: &str, program: &CompiledShaderModule) {
    let prefix = std::env::var_os("XOR_RESOURCE_GPU_REPORT").expect("必须设置实际原件前缀");
    let stem = format!("{}-{kind}-{language}", PathBuf::from(prefix).display());
    save(format!("{stem}-author.txt").into(), author.as_bytes());
    save(
        format!("{stem}-emitted.wgsl").into(),
        program.source().as_bytes(),
    );
}
pub(super) fn observe(owner: &Owner) -> Value {
    // 只复制CPU事实，不让报告/数值结果延长GPU资源或程序票据寿命。
    let mut result = json!({});
    result["adapter"] = json!(format!("{:?}", owner.context.adapter().get_info()));
    result["requested_features"] = json!(format!("{:?}", owner.context.device().features()));
    result["requested_limits"] = json!(format!("{:?}", owner.context.device().limits()));
    result["downlevel"] = json!(format!("{:?}", owner.context.downlevel_capabilities()));
    result["textures"] =
        json!(owner.textures.iter().map(|texture| json!({
        "size":format!("{:?}",texture.size()),"format":format!("{:?}",texture.format()),
        "dimension":format!("{:?}",texture.dimension()),"usage":format!("{:?}",texture.usage())
    })).collect::<Vec<_>>());
    result["buffer_sizes"] = json!(owner
        .buffers
        .iter()
        .map(wgpu::Buffer::size)
        .collect::<Vec<_>>());
    result["actual_leases"] = json!(owner
        .leases
        .iter()
        .map(|lease| [lease.id(), lease.bytes()])
        .collect::<Vec<_>>());
    result["charged_logical_bytes"] =
        json!(owner.leases.iter().map(|lease| lease.bytes()).sum::<u64>());
    result["actual_program_lease_count"] = json!(owner.capacity.count());
    result
}
