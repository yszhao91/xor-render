// 中文注释：场景导入器

use crate::scene_asset::SceneAsset;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// 场景导入器
pub struct SceneImporter;

impl SceneImporter {
    /// 从 JSON 字符串导入场景
    pub fn from_json(json: &str) -> Result<SceneAsset, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// 从文件导入场景
    pub fn import_from_file(path: impl AsRef<Path>) -> io::Result<SceneAsset> {
        let mut file = File::open(path)?;
        let mut contents = String::new();
        file.read_to_string(&mut contents)?;

        Self::from_json(&contents).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    /// 验证场景文件扩展名
    pub fn is_valid_extension(path: impl AsRef<Path>) -> bool {
        path.as_ref()
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext == "xscene")
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene_exporter::SceneExporter;

    #[test]
    fn test_import_from_json() {
        let scene = SceneAsset::new("TestScene");
        let json = SceneExporter::to_json(&scene).unwrap();
        let imported = SceneImporter::from_json(&json).unwrap();
        assert_eq!(imported.metadata.name, "TestScene");
    }

    #[test]
    fn test_valid_extension() {
        assert!(SceneImporter::is_valid_extension("scene.xscene"));
        assert!(!SceneImporter::is_valid_extension("scene.json"));
        assert!(!SceneImporter::is_valid_extension("scene.txt"));
    }
}
