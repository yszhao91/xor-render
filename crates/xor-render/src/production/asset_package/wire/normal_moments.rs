//! v9尾目录只保存作者身份及kind5；矩字节始终复用xor-asset唯一codec。
use super::super::{
    RenderAssetPackageError as Error,
    banks::{BlobKind, BlobRecord, DecodedBanks, SourceBanks},
    error::add,
    io::{Reader, Writer, vector},
};
use super::texture::WireTexture;
use crate::production::RenderNormalMomentAsset;
use std::collections::{HashMap, HashSet};

pub(in crate::production::asset_package) struct WireNormalMoments {
    key: String,
    revision: u64,
    bank: u32,
}
pub(in crate::production::asset_package) fn read(
    r: &mut Reader<'_>,
    records: &[BlobRecord],
    used: &mut [bool],
    asset_count: u64,
) -> Result<Vec<WireNormalMoments>, Error> {
    let n = r.count("法线统计目录数", r.limits.max_asset_records, 16)?;
    let mut total = asset_count;
    add(
        "资产总数",
        &mut total,
        n as u64,
        r.limits.max_asset_records.into(),
    )?;
    let mut output = vector(n)?;
    for _ in 0..n {
        let key = r.string()?;
        let revision = r.u64()?;
        let bank = r.u32()?;
        super::reference(records, used, bank, BlobKind::NormalMoments)?;
        output.push(WireNormalMoments {
            key,
            revision,
            bank,
        });
    }
    Ok(output)
}
pub(in crate::production::asset_package) fn write(
    w: &mut Writer,
    pairs: &[RenderNormalMomentAsset],
    banks: &SourceBanks<'_>,
) -> Result<(), Error> {
    w.u32(u32::try_from(pairs.len()).map_err(|_| Error::AllocationFailed)?)?;
    for pair in pairs {
        w.string(&pair.texture_key)?;
        w.u64(pair.texture_revision)?;
        w.u32(banks.normal_moments(&pair.chain)?)?;
    }
    Ok(())
}
/// 全部借用数值、目录、摘要及作者关联在任何大型typed Arc之前完成。
pub(in crate::production::asset_package) fn validate_all(
    pairs: &[WireNormalMoments],
    textures: &[WireTexture],
    records: &[BlobRecord],
    payload: &[u8],
    r: &mut Reader<'_>,
) -> Result<(), Error> {
    if pairs.is_empty() {
        return Ok(());
    }
    let mut authors = HashMap::new();
    authors
        .try_reserve(textures.len())
        .map_err(|_| Error::AllocationFailed)?;
    for texture in textures {
        if authors.insert(texture.key.as_str(), texture).is_some() {
            return Err(Error::invalid("纹理", &texture.key, "重复作者键"));
        }
    }
    let mut keys = HashSet::new();
    keys.try_reserve(pairs.len())
        .map_err(|_| Error::AllocationFailed)?;
    for pair in pairs {
        if pair.key.trim().is_empty() || !keys.insert(pair.key.as_str()) {
            return Err(Error::invalid("法线矩", &pair.key, "空键或重复统计目录"));
        }
        let texture = authors
            .get(pair.key.as_str())
            .filter(|t| t.revision == pair.revision)
            .ok_or_else(|| Error::invalid("法线矩", &pair.key, "作者缺失或revision不匹配"))?;
        let mut mips = vector(texture.mips.len())?;
        for mip in &texture.mips {
            let record = records
                .get(mip.bank as usize)
                .ok_or_else(|| Error::invalid("法线矩", &pair.key, "作者bank缺失"))?;
            mips.push((mip.width, mip.height, record.slice(payload)?));
        }
        let bytes = records[pair.bank as usize].slice(payload)?;
        xor_asset::NormalMomentChain::validate_encoded_against_author(
            bytes,
            texture.srgb,
            texture.mip_provenance,
            mips,
        )
        .map_err(|e| Error::invalid("法线矩", &pair.key, e))?;
        // 一个目录引用两张面，即使alias共享bank仍是真实的两面mip引用。
        r.normal_moment_mips(
            texture
                .mips
                .len()
                .checked_mul(2)
                .ok_or(Error::AllocationFailed)?,
        )?;
    }
    Ok(())
}
pub(in crate::production::asset_package) fn into_assets(
    pairs: Vec<WireNormalMoments>,
    banks: &DecodedBanks,
) -> Result<Vec<RenderNormalMomentAsset>, Error> {
    let mut output = vector(pairs.len())?;
    for pair in pairs {
        output.push(RenderNormalMomentAsset {
            texture_key: pair.key,
            texture_revision: pair.revision,
            chain: banks.normal_moments(pair.bank)?,
        });
    }
    Ok(output)
}
