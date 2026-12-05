use crate::loader::ResourceLoader;
use std::path::Path;
use xor_base::XorResult;

/// 中文说明：TextLoader 用于加载文本资源（JSON、TOML、TXT）。
pub struct TextLoader;

impl TextLoader {
    pub fn new() -> Self {
        Self
    }
}

impl Default for TextLoader {
    fn default() -> Self {
        Self::new()
    }
}

impl ResourceLoader for TextLoader {
    fn extensions(&self) -> &[&str] {
        &["json", "toml", "txt", "md"]
    }

    fn load_sync(&self, path: &Path) -> XorResult<Vec<u8>> {
        std::fs::read(path).map_err(|e| xor_base::XorError::message(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn text_loader_extensions() {
        let loader = TextLoader::new();
        assert!(loader.extensions().contains(&"json"));
        assert!(loader.extensions().contains(&"toml"));
        assert!(loader.extensions().contains(&"txt"));
    }

    #[test]
    fn text_loader_can_load_file() {
        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(b"test content").unwrap();
        temp_file.flush().unwrap();

        let loader = TextLoader::new();
        let result = loader.load_sync(temp_file.path()).unwrap();
        assert_eq!(result, b"test content");
    }
}
