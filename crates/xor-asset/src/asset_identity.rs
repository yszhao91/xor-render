//! 资源虚拟路径到稳定 ID 的项目级覆盖表。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};

use crate::AssetId;

const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Default, Serialize, Deserialize)]
struct IdentityDocument {
    schema_version: u32,
    entries: BTreeMap<String, AssetId>,
}

/// 编辑器移动或重命名资产时写入该表，使资源引用不依赖可变文件名。
#[derive(Debug)]
pub struct AssetIdentityStore {
    path: PathBuf,
    entries: BTreeMap<String, AssetId>,
}

impl AssetIdentityStore {
    pub(crate) fn empty() -> Self {
        Self {
            path: PathBuf::new(),
            entries: BTreeMap::new(),
        }
    }

    /// 打开项目 `.xor/asset-identities.json`；文件不存在时使用空覆盖表。
    pub fn open(project_root: impl AsRef<Path>) -> XorResult<Self> {
        let path = project_root
            .as_ref()
            .join(".xor")
            .join("asset-identities.json");
        if !path.exists() {
            return Ok(Self {
                path,
                entries: BTreeMap::new(),
            });
        }
        let bytes = std::fs::read(&path)
            .map_err(|error| XorError::message(format!("读取资源身份表失败: {error}")))?;
        let document: IdentityDocument = serde_json::from_slice(&bytes)
            .map_err(|error| XorError::message(format!("解析资源身份表失败: {error}")))?;
        if document.schema_version != SCHEMA_VERSION {
            return Err(XorError::message(format!(
                "不支持的资源身份表版本 {}",
                document.schema_version
            )));
        }
        Ok(Self {
            path,
            entries: document.entries,
        })
    }

    /// 返回虚拟路径的稳定 ID；没有覆盖项时仍使用确定性路径 ID。
    pub fn id_for(&self, virtual_path: &str) -> AssetId {
        self.entries
            .get(&identity_key(virtual_path))
            .copied()
            .unwrap_or_else(|| AssetId::from_virtual_path(virtual_path))
    }

    /// 验证持久资源引用的当前路径，确保旧路径新文件不能顶替已被转移的原资源。
    /// 调用方仍须从实际目录选出活跃资源，回收区等未扫描路径不会因此取得资格。
    pub fn verify_reference_path(&self, id: AssetId, virtual_path: &str) -> XorResult<()> {
        if !id.is_valid() || self.id_for(virtual_path) != id {
            return Err(XorError::message("目录路径与持久资源ID不一致"));
        }
        let wanted = identity_key(virtual_path);
        if let Some((owner, _)) = self
            .entries
            .iter()
            .find(|(owner, existing)| **existing == id && owner.as_str() != wanted.as_str())
        {
            return Err(XorError::message(format!(
                "持久资源ID已保留给转移路径 {owner}，不能匹配 {wanted}"
            )));
        }
        Ok(())
    }

    /// 把旧路径的身份转移到新路径并原子持久化。
    pub fn move_path(&mut self, source: &str, destination: &str) -> XorResult<AssetId> {
        let id = self.id_for(source);
        self.move_paths(&[(source.into(), destination.into())])?;
        Ok(id)
    }

    /// 同一次目录移动中的全部路径原子提交；失败恢复原覆盖表。
    pub fn move_paths(&mut self, changes: &[(String, String)]) -> XorResult<()> {
        let previous = self.entries.clone();
        for (source, destination) in changes {
            if let Err(error) = self.stage_move(source, destination) {
                self.entries = previous;
                return Err(error);
            }
        }
        if self.entries == previous {
            return Ok(());
        }
        if let Err(error) = self.persist() {
            self.entries = previous;
            return Err(error);
        }
        Ok(())
    }
    fn stage_move(&mut self, source: &str, destination: &str) -> XorResult<()> {
        let source_key = identity_key(source);
        let destination_key = identity_key(destination);
        if source_key == destination_key {
            return Ok(());
        }
        let id = self
            .entries
            .get(&source_key)
            .copied()
            .unwrap_or_else(|| AssetId::from_virtual_path(source));
        if self
            .entries
            .get(&destination_key)
            .is_some_and(|existing| *existing != id)
        {
            return Err(XorError::message("目标路径已有不同的资源身份"));
        }
        if self.entries.iter().any(|(path, existing)| {
            path != &source_key && path != &destination_key && *existing == id
        }) {
            return Err(XorError::message(format!(
                "资源 ID {} 已被其他路径占用",
                id.as_u64()
            )));
        }
        self.entries.remove(&source_key);
        self.entries.insert(destination_key, id);
        Ok(())
    }

    fn persist(&self) -> XorResult<()> {
        let document = IdentityDocument {
            schema_version: SCHEMA_VERSION,
            entries: self.entries.clone(),
        };
        let bytes = serde_json::to_vec_pretty(&document)
            .map_err(|error| XorError::message(format!("序列化资源身份表失败: {error}")))?;
        let parent = self
            .path
            .parent()
            .ok_or_else(|| XorError::message("资源身份表缺少父目录"))?;
        std::fs::create_dir_all(parent)
            .map_err(|error| XorError::message(format!("创建资源身份目录失败: {error}")))?;
        let temporary = self.path.with_extension("json.tmp");
        let backup = self.path.with_extension("json.bak");
        std::fs::write(&temporary, bytes)
            .map_err(|error| XorError::message(format!("写入资源身份临时文件失败: {error}")))?;
        if self.path.exists() {
            let _ = std::fs::remove_file(&backup);
            std::fs::rename(&self.path, &backup)
                .map_err(|error| XorError::message(format!("备份旧资源身份表失败: {error}")))?;
        }
        if let Err(error) = std::fs::rename(&temporary, &self.path) {
            if backup.exists() {
                let _ = std::fs::rename(&backup, &self.path);
            }
            return Err(XorError::message(format!(
                "原子替换资源身份表失败: {error}"
            )));
        }
        if backup.exists() {
            let _ = std::fs::remove_file(backup);
        }
        Ok(())
    }
}

fn identity_key(path: &str) -> String {
    path.replace('\\', "/").trim_matches('/').to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_filename_cannot_capture_the_identity_after_move_or_delete() {
        use std::fs;

        let directory = tempfile::tempdir().expect("tempdir");
        let root = directory.path();
        let path = "Assets/shader.wgsl";
        let renamed = "Assets/library.wgsl";
        let trash = ".xor/trash/unique";
        let original = b"fn pack() -> u32 { return 11u; }";
        fs::create_dir(root.join("Assets")).unwrap();
        fs::write(root.join(path), original).unwrap();
        let mut store = AssetIdentityStore::open(root).expect("open");
        let id = store.id_for(path);
        assert!(store.verify_reference_path(id, path).is_ok());

        fs::rename(root.join(path), root.join(renamed)).unwrap();
        store.move_path(path, renamed).expect("move");
        assert_eq!(store.id_for(path), id, "旧文件名仍产生相同fallback");
        assert!(store.verify_reference_path(id, path).is_err());
        assert!(store.verify_reference_path(id, renamed).is_ok());

        fs::create_dir_all(root.join(".xor/trash")).unwrap();
        fs::rename(root.join(renamed), root.join(trash)).unwrap();
        store.move_path(renamed, trash).expect("trash");
        fs::write(root.join(path), b"fn pack() -> u32 { return 99u; }").unwrap();
        let catalog = crate::AssetCatalogScanner::new().scan(root).unwrap();
        assert!(catalog.issues.is_empty());
        let [replacement] = catalog.assets.as_slice() else {
            panic!("回收区外只能看到旧址的替换文件");
        };
        assert_eq!(
            (replacement.virtual_path.as_str(), replacement.id),
            (path, id)
        );
        let mut reopened = AssetIdentityStore::open(root).expect("reopen");
        assert!(
            reopened
                .verify_reference_path(id, &replacement.virtual_path)
                .is_err()
        );

        fs::rename(root.join(path), root.join("Assets/replacement.wgsl")).unwrap();
        fs::rename(root.join(trash), root.join(path)).unwrap();
        reopened.move_path(trash, path).expect("restore");
        assert!(reopened.verify_reference_path(id, path).is_ok());
        assert_eq!(fs::read(root.join(path)).unwrap(), original);
    }

    #[test]
    fn moved_path_keeps_identity_across_reopen() {
        let directory = tempfile::tempdir().expect("tempdir");
        let expected = AssetId::from_virtual_path("Assets/hero.glb");
        let mut store = AssetIdentityStore::open(directory.path()).expect("open");
        assert_eq!(
            store
                .move_path("Assets/hero.glb", "Assets/Models/hero.glb")
                .expect("move"),
            expected
        );

        let reopened = AssetIdentityStore::open(directory.path()).expect("reopen");
        assert_eq!(reopened.id_for("assets/models/HERO.glb"), expected);
    }
}
