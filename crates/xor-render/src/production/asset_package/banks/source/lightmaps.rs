//! 同prepared实际owner编号，不能按key或像素SHA伪合并两个独立来源。
use super::*;
impl<'a> SourceBanks<'a> {
    pub(super) fn collect_lightmaps(
        &mut self,
        assets: &'a RenderAssetSnapshot,
        limits: Limits,
        stats: &mut Stats,
    ) -> Result<(), Error> {
        for source in &assets.lightmaps {
            self.insert(
                lightmap_identity(source),
                Source::Lightmap(source),
                limits,
                stats,
            )?;
        }
        Ok(())
    }
    // canonical目录可能小于原Vec.capacity；同bank冷扫描一次校正实际owner费用。
    pub(super) fn lightmap_encode_sources_bytes(&self, stats: &Stats) -> Result<u64, Error> {
        let mut retained = stats.decoded_unique_payload_bytes;
        for value in &self.sources {
            if let Source::Lightmap(actual) = value {
                let actual_bytes = actual
                    .logical_source_bytes()
                    .map_err(|e| Error::invalid("光照图", actual.key(), e))?;
                let planned = super::super::lightmap_budget::source_bytes(actual, self.limits)?;
                retained = retained
                    .checked_add(actual_bytes.saturating_sub(planned))
                    .ok_or_else(|| Error::invalid("光照图", "", "联合容量溢出"))?;
            }
        }
        Ok(retained)
    }
    pub fn lightmap(&self, source: &crate::production::RenderLightmapAsset) -> Result<u32, Error> {
        self.lookup(lightmap_identity(source))
    }
}
fn lightmap_identity(source: &crate::production::RenderLightmapAsset) -> (u8, usize, usize) {
    (BlobKind::Lightmap as u8, source.source_owner_identity(), 0)
}
