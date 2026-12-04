//! V31只读控制来源目录；源bank独立kind10，V29/V30字节路径不追加任何字段。
use super::super::{
    RenderAssetPackageError as Error,
    banks::{BlobKind, BlobRecord, DecodedBanks, SourceBanks},
    error::add,
    io::{Reader, Writer, vector},
};
use crate::production::RenderTerrainControlAsset;

pub(in crate::production::asset_package) struct WireControl {
    key: String,
    revision: u64,
    bank: u32,
}
pub(in crate::production::asset_package) fn write(
    w: &mut Writer,
    sources: &[RenderTerrainControlAsset],
    banks: &SourceBanks<'_>,
) -> Result<(), Error> {
    w.u32(sources.len() as u32)?;
    for source in sources {
        w.string(source.key())?;
        w.u64(source.revision())?;
        w.u32(banks.terrain_control(source.source())?)?;
    }
    Ok(())
}
pub(in crate::production::asset_package) fn read(
    r: &mut Reader<'_>,
    records: &[BlobRecord],
    used: &mut [bool],
    assets: u64,
) -> Result<Vec<WireControl>, Error> {
    let count = r.count("控制源目录", r.limits.max_asset_records, 16)?;
    let mut total = assets;
    add(
        "资产总数",
        &mut total,
        count as u64,
        r.limits.max_asset_records.into(),
    )?;
    let mut result = vector(count)?;
    let mut keys = std::collections::HashSet::new();
    keys.try_reserve(count)
        .map_err(|_| Error::AllocationFailed)?;
    for _ in 0..count {
        let item = WireControl {
            key: r.string()?,
            revision: r.u64()?,
            bank: r.u32()?,
        };
        super::reference(records, used, item.bank, BlobKind::TerrainControl)?;
        if item.key.trim().is_empty() || item.revision == 0 || !keys.insert(item.key.clone()) {
            return Err(Error::invalid(
                "控制源",
                &item.key,
                "来源key/revision/重复目录无效",
            ));
        }
        result.push(item);
    }
    Ok(result)
}
pub(in crate::production::asset_package) fn into_assets(
    items: Vec<WireControl>,
    banks: &DecodedBanks,
) -> Result<Vec<RenderTerrainControlAsset>, Error> {
    let mut result = vector(items.len())?;
    for item in items {
        result.push(
            RenderTerrainControlAsset::from_payload(
                item.key,
                item.revision,
                banks.terrain_control(item.bank)?,
            )
            .map_err(|e| Error::invalid("控制源", "", e))?,
        );
    }
    Ok(result)
}
