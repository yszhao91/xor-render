use crate::loader::ResourceLoader;
use std::path::Path;
use xor_base::XorResult;

/// JSON配置文件加载器
pub struct JsonLoader;

impl ResourceLoader for JsonLoader {
    fn load_sync(&self, path: &Path) -> XorResult<Vec<u8>> {
        std::fs::read(path)
            .map_err(|e| xor_base::XorError::message(format!("Failed to read JSON file: {}", e)))
    }

    fn extensions(&self) -> &[&str] {
        &["json"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_json_loader_valid() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(file, r#"{{"name": "test", "value": 42}}"#).unwrap();

        let loader = JsonLoader;
        let data = loader.load_sync(file.path()).unwrap();
        let result: serde_json::Value = serde_json::from_slice(&data).unwrap();

        assert_eq!(result["name"], "test");
        assert_eq!(result["value"], 42);
    }

    #[test]
    fn test_json_loader_invalid() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(file, "not valid json").unwrap();

        let loader = JsonLoader;
        let data = loader.load_sync(file.path()).unwrap();
        let result = serde_json::from_slice::<serde_json::Value>(&data);

        assert!(result.is_err());
    }

    #[test]
    fn test_json_loader_extensions() {
        let loader = JsonLoader;
        assert_eq!(loader.extensions(), &["json"]);
    }
}
