// 中文注释：场景导出器

use crate::scene_asset::SceneAsset;
use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

/// 场景导出器
pub struct SceneExporter;

impl SceneExporter {
    /// 导出场景到 JSON 字符串
    pub fn to_json(scene: &SceneAsset) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(scene)
    }

    /// 导出场景到文件
    pub fn export_to_file(scene: &SceneAsset, path: impl AsRef<Path>) -> io::Result<()> {
        let json =
            Self::to_json(scene).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

        let mut file = File::create(path)?;
        file.write_all(json.as_bytes())?;
        Ok(())
    }

    /// 确保文件扩展名为 .xscene
    pub fn ensure_extension(path: impl AsRef<Path>) -> std::path::PathBuf {
        let path = path.as_ref();
        if path.extension().and_then(|s| s.to_str()) == Some("xscene") {
            path.to_path_buf()
        } else {
            path.with_extension("xscene")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_export_to_json() {
        let scene = SceneAsset::new("TestScene");
        let json = SceneExporter::to_json(&scene).unwrap();
        assert!(json.contains("TestScene"));
        assert!(json.contains("metadata"));
        assert!(json.contains("entities"));
    }

    #[test]
    fn test_ensure_extension() {
        let path1 = SceneExporter::ensure_extension("scene");
        assert_eq!(path1.extension().unwrap(), "xscene");

        let path2 = SceneExporter::ensure_extension("scene.xscene");
        assert_eq!(path2.extension().unwrap(), "xscene");

        let path3 = SceneExporter::ensure_extension("scene.json");
        assert_eq!(path3.extension().unwrap(), "xscene");
    }
}
