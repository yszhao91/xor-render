//! 原项目cache诊断/冷回收接口；绝不调用忘记作者版本的clear_cache。
use super::*;
impl ImportPipeline {
    pub fn cook_artifact_cache_stats(&self) -> CookArtifactCacheStats {
        let Some(cache) = &self.artifact_cache else {
            return Default::default();
        };
        let cache = cache.lock();
        let mut stats = cache.stats.clone();
        stats.enabled = cache.enabled();
        stats
    }
    /// 只缩小/关闭本地产物额度；超过首批上限拒绝，不能借此扩大CPU预算。
    pub fn set_cook_artifact_cache_limits(&self, limits: CookArtifactCacheLimits) -> XorResult<()> {
        if limits.max_disk_bytes > 4 << 30
            || limits.max_records > 100_000
            || limits.max_index_bytes > 64 << 20
        {
            return Err(fail("产物额度不能超过本批上限"));
        }
        if let Some(cache) = &self.artifact_cache {
            let mut cache = cache.lock();
            cache.limits = limits;
            if cache.lock.is_some() {
                cache.prune()?;
                cache.sweep()?;
            }
        }
        Ok(())
    }
    /// 等待同项目活动读取/写入退出后清除派生产物，作者proof/version仍保留。
    pub fn clear_cook_artifacts(&self) -> XorResult<()> {
        if let Some(cache) = &self.artifact_cache {
            let mut cache = cache.lock();
            if cache.lock.is_none() {
                return Err(fail("无项目产物写锁"));
            }
            cache.entries.clear();
            cache.persist()?;
            cache.sweep()?;
        }
        Ok(())
    }
}
