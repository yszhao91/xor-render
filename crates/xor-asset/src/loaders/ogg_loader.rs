use crate::loader::ResourceLoader;
use std::path::Path;
use xor_base::XorResult;

/// OGG音频文件加载器
pub struct OggLoader;

impl ResourceLoader for OggLoader {
    fn load_sync(&self, path: &Path) -> XorResult<Vec<u8>> {
        std::fs::read(path)
            .map_err(|e| xor_base::XorError::message(format!("Failed to read OGG file: {}", e)))
    }

    fn extensions(&self) -> &[&str] {
        &["ogg"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_ogg_loader_valid() {
        let mut file = NamedTempFile::new().unwrap();
        // OGG文件头标识
        file.write_all(b"OggS").unwrap();
        file.write_all(&[0u8; 100]).unwrap();

        let loader = OggLoader;
        let data = loader.load_sync(file.path()).unwrap();

        assert_eq!(&data[0..4], b"OggS");
    }

    #[test]
    fn test_ogg_loader_extensions() {
        let loader = OggLoader;
        assert_eq!(loader.extensions(), &["ogg"]);
    }
}
