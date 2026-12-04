//! 严格RGBE→线性RGBA32F；头已有限解析，CPU全任务峰值已准入才创建像素向量。
use super::{
    header, validation, EnvironmentImportContext, EnvironmentImportError,
    EnvironmentImportSettings, EnvironmentPayload,
};
use image::{codecs::hdr::HdrDecoder, ImageDecoder};
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
};
pub struct EnvironmentImporter;
impl EnvironmentImporter {
    /// 内嵌或已读取的 HDR 使用同一受限头解析、RGBE 解码与线性载荷合同。
    pub fn load_payload_bytes(
        encoded: &[u8],
        settings: &EnvironmentImportSettings,
        context: &EnvironmentImportContext,
    ) -> Result<EnvironmentPayload, EnvironmentImportError> {
        from_bytes(encoded, settings, context)
    }

    /// 独立HDR照明入口；曝光只记录，不进行sRGB、RGBA8或1/64转换。
    pub fn load_payload(
        path: &Path,
        settings: &EnvironmentImportSettings,
        context: &EnvironmentImportContext,
    ) -> Result<EnvironmentPayload, EnvironmentImportError> {
        validate_path(path)?;
        let mut file = File::open(path)?;
        let length = file.metadata()?.len();
        let encoded = read_encoded_file(&mut file, length, context)?;
        from_bytes(&encoded, settings, context)
    }
}
pub(super) fn from_bytes(
    encoded: &[u8],
    _settings: &EnvironmentImportSettings,
    context: &EnvironmentImportContext,
) -> Result<EnvironmentPayload, EnvironmentImportError> {
    context.admit_header(encoded.len() as u64)?;
    let header = header::read(&mut Cursor::new(encoded), context)?;
    context.admitted_peak_bytes(header.width, header.height, encoded.len() as u64)?;
    decode_header(encoded, header)
}
pub(super) fn decode_header(
    encoded: &[u8],
    header: header::Header,
) -> Result<EnvironmentPayload, EnvironmentImportError> {
    let rgba = decode_pixels(encoded, &header)?;
    EnvironmentPayload::from_rgba32f(header.width, header.height, rgba.into(), header.metadata)
}

/// 原RGBE主体唯一解码算法；输出仍由领域可信载荷构造完成数值验证。
pub(super) fn decode_pixels(
    encoded: &[u8],
    header: &header::Header,
) -> Result<Vec<[f32; 4]>, EnvironmentImportError> {
    // 只规范化受限头的CRLF；实际RGBE主体不复制，严格decoder仍检查扫描行与长度。
    let source =
        Cursor::new(header.canonical.as_slice()).chain(Cursor::new(&encoded[header.raw_bytes..]));
    let decoder =
        HdrDecoder::new(source).map_err(|e| EnvironmentImportError::Decode(e.to_string()))?;
    if decoder.dimensions() != (header.width, header.height) {
        return Err(EnvironmentImportError::InvalidHeader(
            "HDR预检与严格decoder尺寸不一致",
        ));
    }
    let bytes = validation::byte_count(header.width, header.height, 12)?;
    let mut rgb = vec![0; bytes];
    decoder
        .read_image(&mut rgb)
        .map_err(|e| EnvironmentImportError::Decode(e.to_string()))?;
    let pixels = validation::byte_count(header.width, header.height, 1)?;
    let mut rgba = Vec::with_capacity(pixels);
    // image0.25.5 RGB32F输出为本机f32字节；源RGBE本身不存在alpha。
    for pixel in rgb.as_chunks::<12>().0 {
        let component = |i| f32::from_ne_bytes(pixel[i..i + 4].try_into().expect("RGB32F完整分量"));
        rgba.push([component(0), component(4), component(8), 1.0]);
    }
    drop(rgb); // Arc转换前先退RGB输出，实际峰值保持在48WH保守额内。
    Ok(rgba)
}

pub(super) fn validate_path(path: &Path) -> Result<(), EnvironmentImportError> {
    if path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("hdr"))
    {
        Ok(())
    } else {
        Err(EnvironmentImportError::Unsupported(
            "照明环境入口仅接受.hdr文件",
        ))
    }
}

pub(super) fn read_encoded_file(
    file: &mut File,
    length: u64,
    context: &EnvironmentImportContext,
) -> Result<Vec<u8>, EnvironmentImportError> {
    context.admit_header(length)?;
    let capacity = usize::try_from(length).map_err(|_| EnvironmentImportError::CapacityOverflow)?;
    let mut encoded = Vec::new();
    encoded
        .try_reserve_exact(capacity)
        .map_err(|e| EnvironmentImportError::Io(e.to_string()))?;
    // 固定长度读入，不让增长1B触发Vec扩容；同步路径仍只解析一次头。
    encoded.resize(capacity, 0);
    file.read_exact(&mut encoded)?;
    let mut extra = [0];
    if file.read(&mut extra)? != 0 {
        return Err(EnvironmentImportError::Io(
            "HDR文件在导入期间改变长度".into(),
        ));
    }
    Ok(encoded)
}
