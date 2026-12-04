//! 真实Importer→旧完整构造/实际public构造→第二次文件digest，全部同步段独立留存。
use super::*;
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::PathBuf};
use xor_asset::{EnvironmentImportContext, EnvironmentImportSettings};

fn source(maximum: bool) -> (PathBuf, &'static str, u64, u32, u32) {
    let (file, sha, bytes, width, height) = if maximum {
        (
            "direction-gray-max-4096x2048.hdr",
            "620f4e8e52affc53363aa742f1e807e3cfa4c220dd353b2102b852dc901bb4d6",
            1107476,
            4096,
            2048,
        )
    } else {
        (
            "direction-gray-default-1024x512.hdr",
            "aab96d69441c40e210de47f523f71834129de8cac2211e485162224b33bf6cae",
            226472,
            1024,
            512,
        )
    };
    (
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../process/evidence/renderer/R1-HDR-IBL-2026-10-02-INPUTS-R1")
            .join(file),
        sha,
        bytes,
        width,
        height,
    )
}
fn file_digest(path: &Path, expected_bytes: u64) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut total = 0_u64;
    let mut buffer = [0_u8; 8192];
    loop {
        let read = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        total = total.checked_add(read as u64).ok_or("文件长度溢出")?;
        if total > expected_bytes {
            return Err("hash读取期间文件增长".into());
        }
        hash.update(&buffer[..read]);
    }
    if total != expected_bytes {
        return Err("hash读取期间文件长度不同".into());
    }
    Ok(model::hex(&hash.finalize()))
}
fn prepare(maximum: bool) -> Result<(PathBuf, model::InputReport), String> {
    let (path, expected_sha, bytes, width, height) = source(maximum);
    let before = path.metadata().map_err(|e| e.to_string())?;
    let started = Instant::now();
    let context = EnvironmentImportContext::default();
    let payload =
        EnvironmentImporter::load_payload(&path, &EnvironmentImportSettings::default(), &context)
            .map_err(|e| e.to_string())?;
    let setup_import = model::micros(started);
    if (payload.width(), payload.height()) != (width, height) {
        return Err("真实HDR尺寸与冻结INPUTS不符".into());
    }
    if payload.metadata().exposure_values() != [0.5, 6.0]
        || payload.metadata().exposure_product() != 3.0
    {
        return Err("真实HDR EXPOSURE元数据改变".into());
    }
    let qualification = fixture::qualify(&payload)?;
    // 不让setup源134MiB持续干扰每次真实链；输出也已在qualify释放。
    drop(payload);
    let sha = file_digest(&path, bytes)?;
    if before.len() != bytes || sha != expected_sha {
        return Err("真实HDR文件身份不同".into());
    }
    let report = model::InputReport {
        case: format!("importer-{width}x{height}-direction-gray"),
        source: path.to_string_lossy().into_owned(),
        qualification,
        input_generation_cpu_us: None,
        first_payload_validation_cpu_us: None,
        setup_import_io_header_decode_validation_cpu_us: Some(setup_import),
        file_sha256: Some(sha),
        file_bytes: Some(bytes),
        admitted_peak_bytes: context
            .admitted_peak_bytes(width, height, bytes)
            .map_err(|e| e.to_string())?,
    };
    Ok((path, report))
}
fn measure(path: &Path, report: &model::InputReport, reference: bool) -> model::Observation {
    let started = Instant::now();
    let mut observation = model::Observation::default();
    let result = (|| -> Result<RenderEnvironmentAsset, String> {
        let before = path.metadata().map_err(|e| e.to_string())?;
        let import_started = Instant::now();
        let payload = EnvironmentImporter::load_payload(
            path,
            &EnvironmentImportSettings::default(),
            &EnvironmentImportContext::default(),
        );
        observation.import_io_header_decode_validation_cpu_us = Some(model::micros(import_started));
        let payload = payload.map_err(|e| e.to_string())?;
        let asset_started = Instant::now();
        let asset = if reference {
            RenderEnvironmentAsset::prepare_for_test(
                "e38-experiment",
                "environment",
                38,
                payload,
                CpuPreparationVariant::Reference,
            )
            .map(|(asset, timings)| {
                observation.profiled = Some(timings);
                asset
            })
        } else {
            // 必须实际公共构造；这里不借profile候选代替生产入口。
            RenderEnvironmentAsset::from_payload("e38-experiment", "environment", 38, payload)
        };
        observation.asset_public_or_reference_cpu_us = Some(model::micros(asset_started));
        let asset = asset.map_err(|e| e.to_string())?;
        let digest_started = Instant::now();
        let digest = file_digest(path, report.file_bytes.ok_or("未固定文件长度")?);
        observation.second_file_digest_io_cpu_us = Some(model::micros(digest_started));
        if Some(digest?) != report.file_sha256 {
            return Err("正式链第二次文件SHA不同".into());
        }
        let after = path.metadata().map_err(|e| e.to_string())?;
        if before.len() != after.len() || before.modified().ok() != after.modified().ok() {
            return Err("真实导入链期间源发生变化".into());
        }
        Ok(asset)
    })();
    observation.wall_cpu_us = Some(model::micros(started));
    observation.failure = match result {
        Ok(asset) => {
            let failure = report.qualification.asset(&asset).err();
            drop(asset);
            failure
        }
        Err(error) => Some(error),
    };
    observation
}
pub(super) fn run(maximum: bool, run: &mut model::Run) {
    match prepare(maximum) {
        Ok((path, report)) => {
            run.inputs.push(report.clone());
            suite::paired(
                run,
                "real-importer-chain",
                &report.case,
                &report.qualification.content_id,
                ["Reference", "PublicCurrent"],
                |choice| measure(&path, &report, choice == "Reference"),
            );
        }
        Err(error) => run
            .setup_errors
            .push(format!("真实Importer maximum={maximum}: {error}")),
    }
}
