use super::super::{
    RenderAssetPackageError as Error,
    banks::{BlobKind, BlobRecord, DecodedBanks, SourceBanks},
    io::{Reader, Writer, vector},
};
use crate::production::{RenderTextureAsset, RenderTextureMip};
#[derive(PartialEq, Eq)]
pub(in crate::production::asset_package) struct WireMip {
    pub width: u32,
    pub height: u32,
    pub bank: u32,
}
pub(in crate::production::asset_package) struct WireTexture {
    pub key: String,
    pub(super) revision: u64,
    pub(super) srgb: bool,
    pub(super) mip_provenance: Option<xor_asset::TextureMipProvenance>,
    pub(super) mips: Vec<WireMip>,
    pub(super) cooked: Option<super::texture_bc7::WireBc7Chain>,
}
pub(in crate::production::asset_package) fn read(
    r: &mut Reader<'_>,
    records: &[BlobRecord],
    used: &mut [bool],
) -> Result<WireTexture, Error> {
    let key = r.string()?;
    let revision = r.u64()?;
    let srgb = r.boolean()?;
    let mip_provenance = { super::provenance::read(r, srgb)? };

    let n = r.mip_count()?;
    if n == 0 {
        return Err(Error::invalid("纹理", &key, "缺mip"));
    }
    let mut mips = vector(n)?;
    let mut expected = None;
    for _ in 0..n {
        let width = r.u32()?;
        let height = r.u32()?;
        let bank = r.u32()?;
        if width == 0 || height == 0 || expected.is_some_and(|e| e != [width, height]) {
            return Err(Error::invalid("纹理", &key, "mip尺寸无效"));
        }
        if expected.is_none() && n > (u32::BITS - width.max(height).leading_zeros()) as usize {
            return Err(Error::invalid("纹理", &key, "超过合法mip链长度"));
        }
        let record = super::reference(records, used, bank, BlobKind::Bytes)?;
        let bytes = u64::from(width)
            .checked_mul(height.into())
            .and_then(|n| n.checked_mul(4));
        if bytes != Some(record.length) {
            return Err(Error::invalid("纹理", &key, "RGBA8长度不匹配"));
        }
        expected = Some([(width / 2).max(1), (height / 2).max(1)]);
        mips.push(WireMip {
            width,
            height,
            bank,
        });
    }
    let cooked = { super::texture_bc7::read(r, records, used, &mips)? };
    Ok(WireTexture {
        key,
        revision,
        srgb,
        mip_provenance,
        mips,
        cooked,
    })
}
impl WireTexture {
    pub fn fits_dimension(&self, dimension: u32) -> bool {
        self.mips.iter().any(|m| m.width.max(m.height) <= dimension)
    }
    pub fn into_asset(
        self,
        banks: &DecodedBanks,
        chains: &mut super::texture_bc7::DecodedChains,
    ) -> Result<RenderTextureAsset, Error> {
        let mut mips = vector(self.mips.len())?;
        for mip in self.mips {
            mips.push(RenderTextureMip {
                width: mip.width,
                height: mip.height,
                rgba8: banks.bytes(mip.bank)?,
            });
        }
        Ok(RenderTextureAsset {
            key: self.key,
            revision: self.revision,
            srgb: self.srgb,
            mip_provenance: self.mip_provenance,
            mips,
            cooked_bc7: chains.resolve(self.cooked, banks)?,
        })
    }
}
pub(in crate::production::asset_package) fn write(
    w: &mut Writer,
    t: &RenderTextureAsset,
    banks: &SourceBanks<'_>,
) -> Result<(), Error> {
    w.string(&t.key)?;
    w.u64(t.revision)?;
    w.boolean(t.srgb)?;

    super::provenance::write(w, t.mip_provenance)?;

    w.u32(t.mips.len() as u32)?;
    for m in &t.mips {
        w.u32(m.width)?;
        w.u32(m.height)?;
        w.u32(banks.bytes(&m.rgba8)?)?;
    }

    super::texture_bc7::write(w, t.cooked_bc7.as_ref(), banks)?;

    Ok(())
}
