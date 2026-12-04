//! 先有界读票据与验证目录结构；外源失效交给冷查询，不使整个目录无法打开。
use super::*;
impl ImportMetadataStore {
    pub(in crate::import_pipeline) fn open(root: &Path) -> XorResult<Self> {
        let root = root.to_path_buf();
        let path = root.join(".xor").join("import-metadata.json");
        let mut store = Self {
            root,
            path,
            records: Vec::new(),
        };
        if !store.path.exists() {
            return Ok(store);
        }
        let bytes = persistence::read(&store.path)?;
        let value: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|e| XorError::message(format!("解析导入元数据失败: {e}")))?;
        let version = match value.get("schema_version") {
            None => 0,
            Some(v) => v
                .as_u64()
                .ok_or_else(|| XorError::message("导入元数据版本必须是非负整数"))?,
        };
        store.records = match version {
            v if v == u64::from(SCHEMA_VERSION) => {
                serde_json::from_value::<MetadataDocument>(value)
                    .map_err(|e| XorError::message(format!("解析导入元数据失败: {e}")))?
                    .records
            }
            0 => records::migrate_v0(value)?,
            _ => {
                return Err(XorError::message(format!(
                    "不支持的导入元数据版本 {version}"
                )))
            }
        };
        store.records.sort_by_key(|r| r.asset_id.as_u64());
        if store
            .records
            .windows(2)
            .any(|r| r[0].asset_id == r[1].asset_id)
        {
            return Err(XorError::message("导入元数据含重复资源ID"));
        }
        for row in &store.records {
            if let Some(proof) = &row.source_proof {
                crate::import_pipeline::source_proof::validate_shape(proof, 1 << 30)?;
                if row.source_path != proof.main.project_path
                    || row.source_size != proof.main.bytes
                    || row.cook_profile.as_ref().is_none_or(|p| p.is_empty())
                    || row.content_hash.is_none()
                    || row.version == 0
                {
                    return Err(XorError::message(
                        "来源证明票据与主路径/配方/成功版本不一致",
                    ));
                }
            } else if row.cook_profile.is_some() {
                return Err(XorError::message("无来源证明的旧票据不能伪造新配方身份"));
            }
        }
        if version != u64::from(SCHEMA_VERSION) {
            store.persist()?
        }
        Ok(store)
    }
}
