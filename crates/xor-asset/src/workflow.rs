//! 资产工作流共享状态与真实纹理缩略图。

use std::path::Path;
use std::sync::Arc;

use xor_base::{XorError, XorResult};

use crate::AssetVersion;

/// 编辑器可观察的导入生命周期；不包含导入器内部实现。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetImportState {
    Direct,
    Pending,
    Ready { version: AssetVersion },
    Stale,
    Unsupported,
    Failed(String),
}

impl AssetImportState {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Direct => "Direct",
            Self::Pending => "Pending",
            Self::Ready { .. } => "Ready",
            Self::Stale => "Stale",
            Self::Unsupported => "Unsupported",
            Self::Failed(_) => "Failed",
        }
    }
}

/// 已解码、已缩放的 RGBA8 缩略图，可跨线程零拷贝提交给 UI。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetThumbnail {
    pub rgba8: Arc<[u8]>,
    pub width: u32,
    pub height: u32,
}

/// 为可解码图片生成最长边不超过 `max_side` 的真实缩略图。
pub fn generate_texture_thumbnail(path: &Path, max_side: u32) -> XorResult<AssetThumbnail> {
    if max_side == 0 {
        return Err(XorError::message("缩略图尺寸必须大于 0"));
    }
    let image = image::open(path).map_err(|error| {
        XorError::message(format!("解码缩略图 {} 失败: {error}", path.display()))
    })?;
    let thumbnail = image.thumbnail(max_side, max_side).to_rgba8();
    Ok(AssetThumbnail {
        width: thumbnail.width(),
        height: thumbnail.height(),
        rgba8: Arc::from(thumbnail.into_raw()),
    })
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn texture_thumbnail_preserves_aspect_ratio_and_real_pixels() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("wide.png");
        let image = image::RgbaImage::from_pixel(8, 4, image::Rgba([12, 34, 56, 255]));
        image.save(&path).expect("test image");

        let thumbnail = generate_texture_thumbnail(&path, 4).expect("thumbnail");

        assert_eq!((thumbnail.width, thumbnail.height), (4, 2));
        assert_eq!(&thumbnail.rgba8[0..4], &[12, 34, 56, 255]);
    }
}
