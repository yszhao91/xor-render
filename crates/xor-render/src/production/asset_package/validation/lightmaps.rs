//! 原资产总额度/字符串预算包含manifest实际引用；sRGB/BC7不属于此HDR类型。
use super::*;
pub(super) fn data(
    assets: &RenderAssetSnapshot,
    limits: Limits,
    strings: &mut u64,
) -> Result<(), Error> {
    let mut keys = HashSet::new();
    let mut owners = HashSet::new();
    for source in &assets.lightmaps {
        unique(&mut keys, source.key(), "光照图")?;
        text(source.key(), limits, strings)?;
        if source.key().len() > 2048 || source.revision() == 0 {
            return Err(Error::invalid("光照图", source.key(), "key或成功修订无效"));
        }
        source
            .manifest()
            .validate(super::super::banks::lightmap_budget::codec_limits(
                limits, 0,
            ))
            .map_err(|e| Error::invalid("光照图", source.key(), e))?;
        // alias共享同一bank目录，作者key逐个计、manifest/元数据只计实际owner一次。
        if !owners.insert(source.source_owner_identity()) {
            continue;
        }
        text(&source.manifest().hdr_path, limits, strings)?;
        for receiver in &source.manifest().receivers {
            text(&receiver.object_id, limits, strings)?;
        }
        for exposure in source.metadata().exposure_encoded() {
            text(exposure, limits, strings)?;
        }
    }
    Ok(())
}
