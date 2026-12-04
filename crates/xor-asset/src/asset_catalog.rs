//! 真实项目文件到稳定资源记录的只读目录索引。

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use xor_base::{XorError, XorResult};

use crate::{AssetId, AssetIdentityStore};
mod classification;
use classification::classify_asset;

/// 运行时与编辑器共享的资源分类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssetKind {
    Model,
    Material,
    Texture,
    Audio,
    Script,
    Animation,
    Scene,
    Prefab,
    Shader,
    Data,
}

/// 目录中的单个真实资源文件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetCatalogEntry {
    pub id: AssetId,
    pub name: String,
    pub virtual_path: String,
    pub source_path: PathBuf,
    pub kind: AssetKind,
    pub byte_len: u64,
    /// 纳秒级修改时间与文件长度共同构成轻量变更指纹。
    pub modified_unix_nanos: u128,
}

/// 不阻断其余目录扫描的文件系统问题。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetCatalogIssue {
    pub path: PathBuf,
    pub message: String,
}

/// 一次确定性的只读目录扫描结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetCatalogSnapshot {
    pub root: PathBuf,
    pub assets: Vec<AssetCatalogEntry>,
    pub issues: Vec<AssetCatalogIssue>,
}

/// 相邻目录快照之间的增量变化。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AssetCatalogDelta {
    pub created: Vec<AssetCatalogEntry>,
    pub modified: Vec<AssetCatalogEntry>,
    pub removed: Vec<AssetCatalogEntry>,
}

impl AssetCatalogDelta {
    pub fn is_empty(&self) -> bool {
        self.created.is_empty() && self.modified.is_empty() && self.removed.is_empty()
    }
}

impl AssetCatalogSnapshot {
    /// 以稳定资源 ID 对比快照，避免文件监控器的重复事件泄漏到编辑器。
    pub fn diff(&self, newer: &Self) -> AssetCatalogDelta {
        let previous = self
            .assets
            .iter()
            .map(|asset| (asset.id, asset))
            .collect::<HashMap<_, _>>();
        let current = newer
            .assets
            .iter()
            .map(|asset| (asset.id, asset))
            .collect::<HashMap<_, _>>();
        let mut delta = AssetCatalogDelta::default();
        for asset in &newer.assets {
            match previous.get(&asset.id) {
                None => delta.created.push(asset.clone()),
                Some(old)
                    if old.byte_len != asset.byte_len
                        || old.modified_unix_nanos != asset.modified_unix_nanos =>
                {
                    delta.modified.push(asset.clone());
                }
                Some(_) => {}
            }
        }
        for asset in &self.assets {
            if !current.contains_key(&asset.id) {
                delta.removed.push(asset.clone());
            }
        }
        delta
    }
}

/// 资源目录扫描器；不读取资源内容，也不拥有加载后的资源。
#[derive(Debug, Clone)]
pub struct AssetCatalogScanner {
    ignored_directories: Vec<String>,
}

impl Default for AssetCatalogScanner {
    fn default() -> Self {
        Self {
            ignored_directories: [
                ".git",
                ".idea",
                ".vscode",
                ".codex",
                ".xor",
                ".xor-cache",
                "node_modules",
                "target",
            ]
            .into_iter()
            .map(str::to_string)
            .collect(),
        }
    }
}

impl AssetCatalogScanner {
    pub fn new() -> Self {
        Self::default()
    }

    /// 追加宿主特有的非资源目录，例如引擎源码或第三方数学库。
    pub fn ignoring_directory(mut self, name: impl Into<String>) -> Self {
        let name = name.into();
        if !self
            .ignored_directories
            .iter()
            .any(|ignored| ignored.eq_ignore_ascii_case(&name))
        {
            self.ignored_directories.push(name);
        }
        self
    }

    /// 扫描项目根目录中的已知资源类型，并按虚拟路径稳定排序。
    pub fn scan(&self, root: impl AsRef<Path>) -> XorResult<AssetCatalogSnapshot> {
        let root = root.as_ref();
        if !root.is_dir() {
            return Err(XorError::io(
                "扫描资源目录",
                format!("目录不存在或不可访问: {}", root.display()),
            ));
        }
        let root = root.to_path_buf();
        let mut snapshot = AssetCatalogSnapshot {
            root: root.clone(),
            assets: Vec::new(),
            issues: Vec::new(),
        };
        let identities = match AssetIdentityStore::open(&root) {
            Ok(store) => store,
            Err(error) => {
                snapshot.issues.push(AssetCatalogIssue {
                    path: root.join(".xor/asset-identities.json"),
                    message: error.to_string(),
                });
                AssetIdentityStore::empty()
            }
        };
        let mut known_ids = HashMap::new();
        self.scan_directory(&root, &root, &identities, &mut known_ids, &mut snapshot);
        snapshot
            .assets
            .sort_by(|left, right| left.virtual_path.cmp(&right.virtual_path));
        Ok(snapshot)
    }

    fn scan_directory(
        &self,
        root: &Path,
        directory: &Path,
        identities: &AssetIdentityStore,
        known_ids: &mut HashMap<AssetId, String>,
        snapshot: &mut AssetCatalogSnapshot,
    ) {
        let read_dir = match fs::read_dir(directory) {
            Ok(entries) => entries,
            Err(error) => {
                snapshot.issues.push(issue(directory, error));
                return;
            }
        };
        let mut entries = Vec::new();
        for entry in read_dir {
            match entry {
                Ok(entry) => entries.push(entry),
                Err(error) => snapshot.issues.push(issue(directory, error)),
            }
        }
        entries.sort_by_key(|entry| entry.file_name().to_string_lossy().to_lowercase());

        for entry in entries {
            let path = entry.path();
            let file_type = match entry.file_type() {
                Ok(file_type) => file_type,
                Err(error) => {
                    snapshot.issues.push(issue(&path, error));
                    continue;
                }
            };
            if file_type.is_symlink() {
                continue;
            }
            if file_type.is_dir() {
                if !self.is_ignored_directory(&entry.file_name().to_string_lossy()) {
                    self.scan_directory(root, &path, identities, known_ids, snapshot);
                }
                continue;
            }
            let Some(kind) = classify_asset(&path) else {
                continue;
            };
            let Ok(relative_path) = path.strip_prefix(root) else {
                continue;
            };
            let virtual_path = virtual_path(relative_path);
            let id = identities.id_for(&virtual_path);
            if let Some(existing_path) = known_ids.get(&id) {
                snapshot.issues.push(AssetCatalogIssue {
                    path,
                    message: format!("资源路径 ID 冲突: {existing_path} 与 {virtual_path}"),
                });
                continue;
            }
            let metadata = match entry.metadata() {
                Ok(metadata) => metadata,
                Err(error) => {
                    snapshot.issues.push(issue(&path, error));
                    continue;
                }
            };
            known_ids.insert(id, virtual_path.clone());
            snapshot.assets.push(AssetCatalogEntry {
                id,
                name: entry.file_name().to_string_lossy().into_owned(),
                virtual_path,
                source_path: path,
                kind,
                byte_len: metadata.len(),
                modified_unix_nanos: metadata
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |duration| duration.as_nanos()),
            });
        }
    }

    fn is_ignored_directory(&self, name: &str) -> bool {
        self.ignored_directories
            .iter()
            .any(|ignored| ignored.eq_ignore_ascii_case(name))
    }
}

fn issue(path: &Path, error: impl std::fmt::Display) -> AssetCatalogIssue {
    AssetCatalogIssue {
        path: path.to_path_buf(),
        message: error.to_string(),
    }
}

fn virtual_path(path: &Path) -> String {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests;
