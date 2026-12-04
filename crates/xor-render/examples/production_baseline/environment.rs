//! 正式HDR源准备和稳态合同；CPU逻辑额度不冒充RSS，Cook不冒充HDR天空背景。
use super::arguments::{Arguments, EnvironmentChoice};
use serde::Serialize;
#[path = "environment/validation.rs"]
mod validation;
#[cfg(test)]
use validation::validate_measured;
pub(super) use validation::FrameContract;
#[cfg(test)]
#[path = "environment/tests.rs"]
mod tests;
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path, time::Instant};
use xor_asset::{EnvironmentImportContext, EnvironmentImportSettings, EnvironmentImporter};
use xor_render::{
    canvas_scene::{CanvasSceneEnvironment, CanvasSceneSnapshot, EnvironmentMode},
    production::{EnvironmentQuantization, RenderAssetSnapshot, RenderEnvironmentAsset},
};

pub(super) struct PreparedEnvironment {
    input: CanvasSceneEnvironment,
    asset: Option<RenderEnvironmentAsset>,
    pub report: Option<EnvironmentSourcePreparation>,
}

#[derive(Serialize)]
pub(super) struct EnvironmentSourcePreparation {
    path: String,
    file_sha256: String,
    content_identity_sha256: String,
    namespace: String,
    key: String,
    revision: u64,
    width: u32,
    height: u32,
    file_bytes: u64,
    rgba32f_bytes: u64,
    rgba16f_bytes: u64,
    /// 首次导入没有旧源；调用者声明的逻辑保留量，不是进程常驻集合。
    context_retained_source_bytes: u64,
    context_admitted_peak_bytes: u64,
    context_max_cpu_peak_bytes: u64,
    import_io_header_decode_validation_cpu_us: f64,
    asset_validation_content_hash_half_pack_cpu_us: f64,
    input_file_digest_io_cpu_us: f64,
    total_cpu_us: f64,
    quantization: EnvironmentQuantization,
    timing_scope: &'static str,
    radiance_policy: &'static str,
    memory_scope: &'static str,
}

pub(super) fn prepare(args: &Arguments) -> Result<PreparedEnvironment, String> {
    let mode = match args.environment {
        EnvironmentChoice::Preview => EnvironmentMode::Preview,
        EnvironmentChoice::Disabled => EnvironmentMode::Disabled,
        EnvironmentChoice::Hdr => EnvironmentMode::HdrIbl,
    };
    let mut input = CanvasSceneEnvironment {
        mode,
        ..Default::default()
    };
    if mode != EnvironmentMode::HdrIbl {
        return Ok(PreparedEnvironment {
            input,
            asset: None,
            report: None,
        });
    }
    let started = Instant::now();
    let path = args
        .environment_source
        .as_deref()
        .ok_or("HDR环境缺少真实源文件")?
        .canonicalize()
        .map_err(|e| format!("环境源路径无效：{e}"))?;
    let before = path.metadata().map_err(|e| e.to_string())?;
    let context = EnvironmentImportContext::default();
    let import_started = Instant::now();
    let payload =
        EnvironmentImporter::load_payload(&path, &EnvironmentImportSettings::default(), &context)
            .map_err(|e| e.to_string())?;
    let import_cpu_us = import_started.elapsed().as_secs_f64() * 1e6;
    let asset_started = Instant::now();
    let asset = RenderEnvironmentAsset::from_payload("baseline-hdr", "environment", 1, payload)
        .map_err(|e| e.to_string())?;
    let asset_cpu_us = asset_started.elapsed().as_secs_f64() * 1e6;
    let admitted = context
        .admitted_peak_bytes(asset.width(), asset.height(), before.len())
        .map_err(|e| e.to_string())?;
    // 导入完成后再独立流式读取文件hash，避免先hash使正式导入的文件缓存预热。
    let digest_started = Instant::now();
    let file_sha256 = file_digest(&path, before.len())?;
    let digest_cpu_us = digest_started.elapsed().as_secs_f64() * 1e6;
    let after = path.metadata().map_err(|e| e.to_string())?;
    if before.len() != after.len() || before.modified().ok() != after.modified().ok() {
        return Err("环境源在准备期间发生变化，拒绝记录不稳定的输入身份".into());
    }
    input.asset_key = Some(asset.asset_key().clone());
    let report = EnvironmentSourcePreparation {
        path: path.to_string_lossy().into_owned(),
        file_sha256,
        content_identity_sha256: hex(&asset.content_id()),
        namespace: asset.namespace().into(),
        key: asset.key().into(),
        revision: asset.revision(),
        width: asset.width(),
        height: asset.height(),
        file_bytes: before.len(),
        rgba32f_bytes: std::mem::size_of_val(asset.rgba32f()) as u64,
        rgba16f_bytes: asset.rgba16f_le().len() as u64,
        context_retained_source_bytes: context.retained_source_bytes,
        context_admitted_peak_bytes: admitted,
        context_max_cpu_peak_bytes: context.max_cpu_peak_bytes,
        import_io_header_decode_validation_cpu_us: import_cpu_us,
        asset_validation_content_hash_half_pack_cpu_us: asset_cpu_us,
        input_file_digest_io_cpu_us: digest_cpu_us,
        total_cpu_us: started.elapsed().as_secs_f64() * 1e6,
        quantization: *asset.quantization(),
        timing_scope:
            "同步聚合耗时；不拆分读取/解码/验证/hash/half内部阶段；文件hash为导入后的独立第二次读取",
        radiance_policy: "PreserveEncodedRadiance；metadata EXPOSURE不再次乘入像素",
        memory_scope: "导入合同的逻辑字节与调用者旧源声明；未测RSS、分配器或驱动VRAM",
    };
    Ok(PreparedEnvironment {
        input,
        asset: Some(asset),
        report: Some(report),
    })
}

impl PreparedEnvironment {
    pub(super) fn apply(&self, scene: &mut CanvasSceneSnapshot, assets: &mut RenderAssetSnapshot) {
        scene.environment = self.input.clone();
        if let Some(asset) = &self.asset {
            assets.environments.push(asset.clone());
        }
    }
}

fn file_digest(path: &Path, expected_bytes: u64) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 8192];
    let mut total = 0u64;
    loop {
        let read = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        total += read as u64;
        if total > expected_bytes {
            return Err("环境源hash读取期间文件增长".into());
        }
        hash.update(&buffer[..read]);
    }
    if total != expected_bytes {
        return Err("环境源hash读取长度变化".into());
    }
    Ok(hex(&hash.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut value = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut value, "{byte:02x}").expect("写入String不会失败");
    }
    value
}
