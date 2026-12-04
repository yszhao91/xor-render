use crate::loader::ResourceLoader;
use std::path::Path;
use xor_base::XorResult;

/// 中文说明：ImageLoader 用于加载图片资源（PNG、JPG、BMP）。
pub struct ImageLoader;

impl ImageLoader {
    pub fn new() -> Self {
        Self
    }
}

impl Default for ImageLoader {
    fn default() -> Self {
        Self::new()
    }
}

impl ResourceLoader for ImageLoader {
    fn extensions(&self) -> &[&str] {
        &["png", "jpg", "jpeg", "bmp", "gif"]
    }

    fn load_sync(&self, path: &Path) -> XorResult<Vec<u8>> {
        std::fs::read(path).map_err(|e| xor_base::XorError::message(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_loader_extensions() {
        let loader = ImageLoader::new();
        assert!(loader.extensions().contains(&"png"));
        assert!(loader.extensions().contains(&"jpg"));
        assert!(loader.extensions().contains(&"jpeg"));
    }
}
