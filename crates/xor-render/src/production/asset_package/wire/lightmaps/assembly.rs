//! 一个bank只decode/prepare一次；全目录其他真实source费用在准备half前计入。
use super::super::super::{RenderAssetPackageLimits as Limits, banks::DecodedBanks};
use super::*;
pub(in crate::production::asset_package) fn into_assets(
    sources: Vec<WireLightmap>,
    banks: &mut DecodedBanks,
    limits: Limits,
    decoded_total: u64,
    retained_wire_bytes: u64,
) -> Result<Vec<RenderLightmapAsset>, Error> {
    let mut result = vector(sources.len())?;
    let mut prepared = std::collections::HashMap::<u32, RenderLightmapAsset>::new();
    prepared
        .try_reserve(sources.len())
        .map_err(|_| Error::AllocationFailed)?;
    for source in sources {
        let asset = if let Some(old) = prepared.get(&source.bank) {
            old.with_identity(source.key.clone(), source.revision)
        } else {
            let payload = banks.take_lightmap(source.bank)?;
            let source_bytes = payload
                .logical_source_bytes()
                .map_err(|e| Error::invalid("光照图", &source.key, e))?;
            let retained = decoded_total
                .checked_sub(source_bytes)
                .and_then(|n| n.checked_add(retained_wire_bytes))
                .ok_or_else(|| Error::invalid("光照图", &source.key, "联合费用失配"))?;
            RenderLightmapAsset::from_payload(
                &source.key,
                source.revision,
                payload,
                super::super::super::banks::lightmap_budget::codec_limits(limits, retained),
            )
        }
        .map_err(|e| Error::invalid("光照图", &source.key, e))?;
        prepared.entry(source.bank).or_insert_with(|| asset.clone());
        result.push(asset);
    }
    Ok(result)
}
