//! V27唯一光照图尾目录；受信仅实际XORLMP01验证与原包完整SHA。
mod assembly;
use super::super::{
    RenderAssetPackageError as Error,
    banks::{BlobKind, BlobRecord, SourceBanks},
    error::add,
    io::{Reader, Writer, vector},
};
use crate::production::RenderLightmapAsset;
pub(in crate::production::asset_package) use assembly::into_assets;
pub(in crate::production::asset_package) struct WireLightmap {
    key: String,
    revision: u64,
    bank: u32,
}
pub(in crate::production::asset_package) fn write(
    w: &mut Writer,
    sources: &[RenderLightmapAsset],
    banks: &SourceBanks<'_>,
) -> Result<(), Error> {
    w.u32(u32::try_from(sources.len()).map_err(|_| Error::AllocationFailed)?)?;
    for source in sources {
        w.string(source.key())?;
        w.u64(source.revision())?;
        w.u32(banks.lightmap(source)?)?;
    }
    Ok(())
}
pub(in crate::production::asset_package) fn read(
    r: &mut Reader<'_>,
    records: &[BlobRecord],
    used: &mut [bool],
    asset_count: u64,
) -> Result<Vec<WireLightmap>, Error> {
    let n = r.count("光照图目录", r.limits.max_asset_records, 16)?;
    let mut total = asset_count;
    add(
        "资产总数",
        &mut total,
        n as u64,
        r.limits.max_asset_records.into(),
    )?;
    let mut result = vector(n)?;
    for _ in 0..n {
        let key = r.string()?;
        let revision = r.u64()?;
        let bank = r.u32()?;
        super::reference(records, used, bank, BlobKind::Lightmap)?;
        result.push(WireLightmap {
            key,
            revision,
            bank,
        });
    }
    Ok(result)
}
pub(in crate::production::asset_package) fn validate_all(
    sources: &[WireLightmap],
) -> Result<(), Error> {
    let mut keys = std::collections::HashSet::new();
    keys.try_reserve(sources.len())
        .map_err(|_| Error::AllocationFailed)?;
    for source in sources {
        if source.key.trim().is_empty()
            || source.key.len() > 2048
            || source.revision == 0
            || !keys.insert(source.key.as_str())
        {
            return Err(Error::invalid(
                "光照图",
                &source.key,
                "空/重复/超长key或零修订",
            ));
        }
    }
    Ok(())
}
