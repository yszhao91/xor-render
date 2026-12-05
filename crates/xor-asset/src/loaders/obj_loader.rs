use crate::loader::ResourceLoader;
use std::path::Path;
use xor_base::XorResult;

/// OBJ模型文件加载器
pub struct ObjLoader;

impl ResourceLoader for ObjLoader {
    fn load_sync(&self, path: &Path) -> XorResult<Vec<u8>> {
        std::fs::read(path)
            .map_err(|e| xor_base::XorError::message(format!("Failed to read OBJ file: {}", e)))
    }

    fn extensions(&self) -> &[&str] {
        &["obj"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_obj_loader_valid() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(file, "# OBJ File").unwrap();
        writeln!(file, "v 0.0 0.0 0.0").unwrap();
        writeln!(file, "v 1.0 0.0 0.0").unwrap();
        writeln!(file, "v 0.0 1.0 0.0").unwrap();
        writeln!(file, "f 1 2 3").unwrap();

        let loader = ObjLoader;
        let data = loader.load_sync(file.path()).unwrap();

        assert!(!data.is_empty());
        assert!(String::from_utf8_lossy(&data).contains("v 0.0 0.0 0.0"));
    }

    #[test]
    fn test_obj_loader_extensions() {
        let loader = ObjLoader;
        assert_eq!(loader.extensions(), &["obj"]);
    }
}
