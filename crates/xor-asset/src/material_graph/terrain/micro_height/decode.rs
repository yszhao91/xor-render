//! 灰度样本读取：检查原IHDR，拒绝彩色/Alpha/低bit源，不做gamma或亮度猜测。
use image::{codecs::png::PngDecoder, DynamicImage, ImageDecoder, Limits};
use std::{
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom},
    path::Path,
};
use xor_base::{XorError, XorResult};

pub(super) const MAX_DECODER_BYTES: u64 = 64 << 20;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct HeightHeader {
    pub extent: [u32; 2],
    pub bits: u8,
}

fn decoder(
    path: &Path,
    max_file_bytes: u64,
) -> XorResult<(PngDecoder<BufReader<File>>, HeightHeader)> {
    let mut file = File::open(path).map_err(error)?;
    if file.metadata().map_err(error)?.len() > max_file_bytes {
        return Err(error("微高度源文件超过有界读取额度"));
    }
    let mut header = [0; 33];
    file.read_exact(&mut header).map_err(error)?;
    if header[..8] != [137, 80, 78, 71, 13, 10, 26, 10]
        || header[8..12] != 13u32.to_be_bytes()
        || &header[12..16] != b"IHDR"
        || !matches!(header[24], 8 | 16)
        || header[25] != 0
    {
        return Err(error(
            "微高度必须为无Alpha的8/16bit灰度PNG；不能从颜色估算高度",
        ));
    }
    let expected = HeightHeader {
        extent: [
            u32::from_be_bytes(header[16..20].try_into().expect("固定四字节")),
            u32::from_be_bytes(header[20..24].try_into().expect("固定四字节")),
        ],
        bits: header[24],
    };
    if expected.extent.iter().any(|v| *v == 0 || *v > 4096) {
        return Err(error("微高度图像尺寸必须为1..4096"));
    }
    file.seek(SeekFrom::Start(0)).map_err(error)?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(MAX_DECODER_BYTES);
    let decoder = PngDecoder::with_limits(BufReader::new(file), limits).map_err(error)?;
    if decoder.is_apng().map_err(error)?
        || decoder.dimensions() != (expected.extent[0], expected.extent[1])
    {
        return Err(error("微高度必须为静态PNG且头尺寸一致"));
    }
    Ok((decoder, expected))
}

pub(super) fn probe(path: &Path, max_file_bytes: u64) -> XorResult<HeightHeader> {
    Ok(decoder(path, max_file_bytes)?.1)
}

/// 保留作者样本bit；16bit归一在写atlas Alpha时发生，不提前降到8bit。
pub(super) fn load(
    path: &Path,
    expected: HeightHeader,
    max_file_bytes: u64,
) -> XorResult<DynamicImage> {
    let (decoder, actual) = decoder(path, max_file_bytes)?;
    if actual != expected {
        return Err(error("准备期间微高度头或bit深度已变化"));
    }
    let image = DynamicImage::from_decoder(decoder).map_err(error)?;
    if !matches!(
        &image,
        DynamicImage::ImageLuma8(_) | DynamicImage::ImageLuma16(_)
    ) {
        return Err(error("微高度解码结果不再是明确灰度样本"));
    }
    Ok(image)
}

fn error(e: impl std::fmt::Display) -> XorError {
    XorError::message(format!("地表微高度源无效：{e}"))
}
