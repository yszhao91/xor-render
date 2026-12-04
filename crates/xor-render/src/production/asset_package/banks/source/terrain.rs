//! 唯一实际source Arc身份共享；不同作者owner即使像素相同也不内容合并。
use super::*;
impl<'a> SourceBanks<'a> {
    pub(super) fn collect_terrain(
        &mut self,
        assets: &'a RenderAssetSnapshot,
        limits: Limits,
        stats: &mut Stats,
    ) -> Result<(), Error> {
        for grid in &assets.terrain_grids {
            add(
                "地形派生实际容量",
                &mut stats.decoded_unique_payload_bytes,
                grid.derived_bytes(),
                limits.max_decoded_payload_bytes,
            )?;
            let source = grid.source();
            self.insert(
                (BlobKind::Heightfield as u8, Arc::as_ptr(source) as usize, 0),
                Source::Heightfield(source),
                limits,
                stats,
            )?;
        }
        Ok(())
    }
    pub(in crate::production::asset_package) fn heightfield(
        &self,
        source: &Arc<xor_asset::HeightfieldPayload>,
    ) -> Result<u32, Error> {
        self.lookup((BlobKind::Heightfield as u8, Arc::as_ptr(source) as usize, 0))
    }
}
