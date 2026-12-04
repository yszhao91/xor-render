//! 先有界捕获主文件，再以同bytes产生payload和冷wire；不复读另一份源作proof。
use super::super::{
    codec, decode, header, EnvironmentImportContext, EnvironmentImportError as Error,
    EnvironmentImportSettings,
};
use std::{fs::File, io::Cursor, path::Path};
use xor_base::{XorError, XorResult};

pub(super) struct Captured {
    pub(super) source: Vec<u8>,
    pub(super) data: Vec<u8>,
}

pub(super) fn load(
    path: &Path,
    context: EnvironmentImportContext,
    settings: EnvironmentImportSettings,
) -> XorResult<Captured> {
    load_inner(path, context, settings).map_err(|e| XorError::message(format!("HDR Cook失败: {e}")))
}
fn load_inner(
    path: &Path,
    context: EnvironmentImportContext,
    _settings: EnvironmentImportSettings,
) -> Result<Captured, Error> {
    decode::validate_path(path)?;
    let mut file = File::open(path)?;
    let file_bytes = file.metadata()?.len();
    let source = decode::read_encoded_file(&mut file, file_bytes, &context)?;
    let actual_header = header::read(&mut Cursor::new(&source), &context)?;
    let limits = codec::EnvironmentPayloadLimits {
        max_cpu_peak_bytes: context.max_cpu_peak_bytes,
        max_dimension: context.max_dimension,
        max_metadata_bytes: context.max_header_bytes.min(65_536),
        retained_source_bytes: context
            .retained_source_bytes
            .checked_add(file_bytes)
            .ok_or(Error::CapacityOverflow)?,
        ..Default::default()
    };
    // 原decoder的48WH包络，以及之后source+payload+wire共存，两阶段都先准入。
    context.admitted_peak_bytes(actual_header.width, actual_header.height, file_bytes)?;
    let wire_bytes = codec::size_for(
        actual_header.width,
        actual_header.height,
        &actual_header.metadata,
        limits,
    )?;
    let rgba_bytes = u64::from(actual_header.width)
        .checked_mul(u64::from(actual_header.height))
        .and_then(|n| n.checked_mul(16))
        .ok_or(Error::CapacityOverflow)?;
    let metadata_allowance = context.header_allowance_bytes()?;
    let encoding_peak = wire_bytes
        .checked_add(rgba_bytes)
        .and_then(|n| n.checked_add(file_bytes))
        .and_then(|n| n.checked_add(metadata_allowance))
        .and_then(|n| n.checked_add(context.retained_source_bytes))
        .ok_or(Error::CapacityOverflow)?;
    super::super::context::check(
        "HDR Cook编码CPU峰值",
        encoding_peak,
        context.max_cpu_peak_bytes,
    )?;
    let payload = decode::decode_header(&source, actual_header)?;
    let data = codec::encode_environment_payload(&payload, limits)?;
    drop(payload); // 发布data/proof前退出临时RGBA32F；旧source仍由真实source拥有者计入。
    Ok(Captured { source, data })
}
