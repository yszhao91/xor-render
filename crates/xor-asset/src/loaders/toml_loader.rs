use crate::loader::ResourceLoader;
use std::path::Path;
use xor_base::XorResult;

/// TOML配置文件加载器
pub struct TomlLoader;

impl ResourceLoader for TomlLoader {
    fn load_sync(&self, path: &Path) -> XorResult<Vec<u8>> {
        std::fs::read(path)
            .map_err(|e| xor_base::XorError::message(format!("Failed to read TOML file: {}", e)))
    }

    fn extensions(&self) -> &[&str] {
        &["toml"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_toml_loader_valid() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(file, "[package]").unwrap();
        writeln!(file, "name = \"test\"").unwrap();
        writeln!(file, "version = \"1.0.0\"").unwrap();

        let loader = TomlLoader;
        let data = loader.load_sync(file.path()).unwrap();
        let result: toml::Value = toml::from_str(&String::from_utf8(data).unwrap()).unwrap();

        assert_eq!(result["package"]["name"].as_str(), Some("test"));
        assert_eq!(result["package"]["version"].as_str(), Some("1.0.0"));
    }

    #[test]
    fn test_toml_loader_invalid() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(file, "not valid toml [[[").unwrap();

        let loader = TomlLoader;
        let data = loader.load_sync(file.path()).unwrap();
        let result = toml::from_str::<toml::Value>(&String::from_utf8(data).unwrap());

        assert!(result.is_err());
    }

    #[test]
    fn test_toml_loader_extensions() {
        let loader = TomlLoader;
        assert_eq!(loader.extensions(), &["toml"]);
    }
}
