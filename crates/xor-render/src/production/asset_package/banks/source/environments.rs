//! 实际prepared owner编号，不以像素摘要合并独立来源。
use super::*;
impl<'a> SourceBanks<'a> {
    pub(super) fn collect_environments(
        &mut self,
        assets: &'a RenderAssetSnapshot,
        limits: Limits,
        stats: &mut Stats,
    ) -> Result<(), Error> {
        for source in &assets.environments {
            self.insert(
                environment_identity(source),
                Source::Environment(source),
                limits,
                stats,
            )?;
        }
        Ok(())
    }
    pub fn environment(
        &self,
        source: &crate::production::RenderEnvironmentAsset,
    ) -> Result<u32, Error> {
        self.lookup(environment_identity(source))
    }
}
pub(super) fn environment_identity(
    source: &crate::production::RenderEnvironmentAsset,
) -> (u8, usize, usize) {
    (
        BlobKind::Environment as u8,
        source.source_owner_identity(),
        0,
    )
}
