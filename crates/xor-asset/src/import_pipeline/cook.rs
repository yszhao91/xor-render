//! 严格Cook与允许复用Cook共享真实执行器和原publish_cook authority。
use super::*;
impl ImportPipeline {
    /// 原接口始终重算；任何缓存状态都不能跳过实际producer。
    pub fn cook_as(
        &self,
        asset_id: AssetId,
        path: &Path,
        options: &ImportOptions,
        profile: &str,
        max_source_bytes: u64,
    ) -> XorResult<ImportResult> {
        self.execute_cook(cook_execute::CookRequest {
            asset_id,
            path,
            options,
            profile,
            max_source_bytes,
            roles: None,
            reuse: false,
        })
        .map(|result| result.imported)
    }
    /// 仅经过源/producer/wire借用验证后复用；缺源或失败仍按真实Cook返回错误。
    pub fn cook_or_reuse_as(
        &self,
        asset_id: AssetId,
        path: &Path,
        options: &ImportOptions,
        profile: &str,
        max_source_bytes: u64,
    ) -> XorResult<ImportResult> {
        self.execute_cook(cook_execute::CookRequest {
            asset_id,
            path,
            options,
            profile,
            max_source_bytes,
            roles: None,
            reuse: true,
        })
        .map(|result| result.imported)
    }
    /// 返回同一稳定ID的持久配方；无记录才使用调用者默认配方。
    pub fn stored_import_options(
        &self,
        asset_id: &AssetId,
        path: &Path,
    ) -> XorResult<Option<ImportOptions>> {
        let Some(store) = &self.metadata_store else {
            return Ok(None);
        };
        store.lock().options_for_source(asset_id, path)
    }
}
