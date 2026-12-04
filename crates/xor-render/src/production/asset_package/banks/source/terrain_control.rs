//! 原共享源bank收集与有界控制encode，保原不可变Arc身份而非另建下载/作者来源。
use super::*;
impl<'a> SourceBanks<'a> {
    pub(super) fn collect_terrain_controls(
        &mut self,
        assets: &'a RenderAssetSnapshot,
        limits: Limits,
        stats: &mut Stats,
    ) -> Result<(), Error> {
        for asset in &assets.terrain_controls {
            self.insert(
                control_identity(asset.source()),
                Source::TerrainControl(asset.source()),
                limits,
                stats,
            )?;
        }
        Ok(())
    }
    pub(in crate::production::asset_package) fn terrain_control(
        &self,
        source: &Arc<xor_asset::TerrainControlPayload>,
    ) -> Result<u32, Error> {
        self.ids
            .get(&control_identity(source))
            .copied()
            .ok_or_else(|| Error::invalid("控制源", "", "源未纳入原bank"))
    }
    pub(super) fn preflight_controls(
        &self,
        limits: Limits,
        stats: &Stats,
        metadata_capacity: u64,
        writer_capacity: u64,
    ) -> Result<(), Error> {
        for source in &self.sources {
            if let Source::TerrainControl(payload) = source {
                let codec = super::super::control_budget::encoding_limits(
                    limits,
                    stats,
                    metadata_capacity,
                    payload.logical_bytes(),
                    writer_capacity,
                )?;
                xor_asset::encoded_terrain_control_payload_byte_len(payload, codec)
                    .map_err(|e| Error::invalid("控制源", "", e))?;
            }
        }
        Ok(())
    }
}
fn control_identity(source: &Arc<xor_asset::TerrainControlPayload>) -> (u8, usize, usize) {
    (
        BlobKind::TerrainControl as u8,
        Arc::as_ptr(source) as usize,
        0,
    )
}
