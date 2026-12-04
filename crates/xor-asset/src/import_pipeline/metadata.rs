//! 项目持久导入票据装配；类型、加载、变更与冷查询各自拆分。
use super::ImportedSourceProof;
use crate::{AssetId, AssetVersion, ImportOptions};
use std::path::{Path, PathBuf};
use xor_base::{XorError, XorResult};

const SCHEMA_VERSION: u32 = 1;
mod records;
use records::{ImportMetadataRecord, MetadataDocument};
mod changes;
mod cooked;
mod loading;
mod lookup;
mod persistence;
#[cfg(test)]
mod tests;

pub(super) struct ImportMetadataStore {
    pub(super) root: PathBuf,
    path: PathBuf,
    records: Vec<ImportMetadataRecord>,
}

impl ImportMetadataStore {
    pub(super) fn records(&self) -> &[ImportMetadataRecord] {
        &self.records
    }

    pub(super) fn resolve_source_path(&self, value: &str) -> PathBuf {
        let path = PathBuf::from(value);
        if path.is_absolute() {
            path
        } else {
            self.root.join(path)
        }
    }
}
