//! 仅有限IR链接GPU微验；不接生产Surface/PBR、不持新资源银行或预算Owner。
mod render;
use super::{AUTHOR, HOST, linked_probe};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs::OpenOptions, path::PathBuf, sync::Arc};
use xor_gpu::{GpuContext, GpuInstance};

pub(super) const VERTEX_MARKER: &str = "// 仅GPU微验的可信全屏顶点入口。";
fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[test]
#[ignore = "真实DX12/Vulkan IR直达全图微验，须独立f32 oracle及报告路径"]
fn linked_anonymous_results_render_native_ir() {
    let report_path = PathBuf::from(
        std::env::var_os("XOR_SURFACE_IR_LINK_GPU_REPORT").expect("必须提供新的GPU微验报告路径"),
    );
    let (report, failure) = match run() {
        Ok(report) => (report, None),
        Err(error) => (
            json!({"status":"failed","error":error,"author_sha256":sha(AUTHOR.as_bytes()),"host_sha256":sha(HOST.as_bytes())}),
            Some(error),
        ),
    };
    if let Some(parent) = report_path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&report_path)
        .unwrap();
    serde_json::to_writer_pretty(file, &report).unwrap();
    if let Some(error) = failure {
        panic!("实际Surface IR微验失败：{error}");
    }
}

fn run() -> Result<Value, String> {
    let module = linked_probe(AUTHOR, HOST, Default::default()).map_err(|e| e.to_string())?;
    // 这是实际传给WGPU的IR的Debug证据快照，不是稳定语义身份；不用writer/新序列化算法。
    let module_debug_sha256 = sha(format!("{module:#?}").as_bytes());
    let (requested_backend, context) = context()?;
    let adapter = context.adapter().get_info();
    let (actual_bytes, sequence) = render::read(&context, module)?;
    if actual_bytes.len() != 7 * 5 * 16 {
        return Err("实际紧密读回长度不符7×5 RGBA32Float".into());
    }
    let original_host = HOST
        .split_once(VERTEX_MARKER)
        .ok_or("可信host缺顶点标记")?
        .0;
    Ok(json!({
        "status":"gpu_completed_awaiting_independent_oracle",
        "requested_backend":requested_backend,"backend":format!("{:?}",adapter.backend),
        "adapter":format!("{adapter:?}"),"extent":[7,5],"format":"Rgba32Float",
        "sample_count":1,"viewport":[0,0,7,5],"row_bytes":112,"staging_pitch_bytes":256,
        "actual_bytes":actual_bytes,"submission_sequence":sequence,
        "author_sha256":sha(AUTHOR.as_bytes()),"host_sha256":sha(HOST.as_bytes()),
        "original_fragment_host_sha256":sha(original_host.as_bytes()),
        "original_host_is_prefix":true,"module_debug_sha256":module_debug_sha256,
        "module_hash_representation":"naga29 Module Debug; evidence snapshot, not stable semantic identity",
        "shader_source":"wgpu ShaderSource::Naga(Cow::Owned(validated linked module))",
        "frame_submission":"original GpuContext.create_frame_encoder/submit_frame",
        "validation_scope":"validation/internal/oom scopes all completed without error",
        "scope":"test-only fixed fullscreen IR proof; no production PBR, Host or budget completion",
    }))
}

fn context() -> Result<(String, Arc<GpuContext>), String> {
    let name = std::env::var("XOR_RENDER_TEST_BACKEND").map_err(|e| e.to_string())?;
    let backend = match name.as_str() {
        "dx12" => wgpu::Backends::DX12,
        "vulkan" => wgpu::Backends::VULKAN,
        _ => return Err(format!("本微验只接受明确DX12/Vulkan后端，实际{name}")),
    };
    let instance = GpuInstance::new(wgpu::InstanceDescriptor {
        backends: backend,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let context = pollster::block_on(GpuContext::request_owned(
        instance,
        &wgpu::RequestAdapterOptions::default(),
        |_| wgpu::DeviceDescriptor::default(),
    ))
    .map_err(|e| e.to_string())?;
    let actual = match context.adapter().get_info().backend {
        wgpu::Backend::Dx12 => wgpu::Backends::DX12,
        wgpu::Backend::Vulkan => wgpu::Backends::VULKAN,
        other => return Err(format!("实际适配器不是验收后端：{other:?}")),
    };
    if !backend.contains(actual) {
        return Err("实际后端不符显式选择，不能静默回退".into());
    }
    Ok((name, context))
}
