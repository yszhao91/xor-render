//! 环境完整目录与内嵌元数据沿原全局字符串/count额度，不创建预览回退。
use super::*;
pub(super) fn data(
    assets: &RenderAssetSnapshot,
    limits: Limits,
    strings: &mut u64,
) -> Result<(), Error> {
    let mut keys = HashSet::new();
    let mut sources = HashSet::new();
    keys.try_reserve(assets.environments.len())
        .map_err(|_| Error::AllocationFailed)?;
    sources
        .try_reserve(assets.environments.len())
        .map_err(|_| Error::AllocationFailed)?;
    for source in &assets.environments {
        source
            .asset_key()
            .validate()
            .map_err(|e| Error::invalid("环境", source.key(), e))?;
        if !keys.insert((source.namespace(), source.key())) {
            return Err(Error::invalid("环境", source.key(), "重复namespace/key"));
        }
        text(source.namespace(), limits, strings)?;
        text(source.key(), limits, strings)?;
        if sources.insert(source.source_owner_identity()) {
            for value in source.metadata().exposure_encoded() {
                text(value, limits, strings)?;
            }
        }
    }
    Ok(())
}
