//! v2派生目录：先验证borrowed摘要，再还原真实共享block和链owner。
use super::super::{
    RenderAssetPackageError as Error,
    banks::{BlobKind, BlobRecord, DecodedBanks, SourceBanks},
    io::{Reader, Writer, vector},
};
use super::texture::{WireMip, WireTexture};
use std::{collections::HashSet, sync::Arc};
use xor_asset::{Bc7Mip, CookedBc7Chain};

#[derive(PartialEq, Eq)]
pub(super) struct WireBc7Chain {
    owner: u32,
    author: [u8; 32],
    profile: [u8; 32],
    encoded: [u8; 32],
    mips: Vec<WireMip>,
}
pub(super) fn read(
    r: &mut Reader<'_>,
    records: &[BlobRecord],
    used: &mut [bool],
    author: &[WireMip],
) -> Result<Option<WireBc7Chain>, Error> {
    if !r.boolean()? {
        return Ok(None);
    }
    let owner = r.u32()?;
    let author_digest = r.take(32)?.try_into().unwrap();
    let profile = r.take(32)?.try_into().unwrap();
    let encoded = r.take(32)?.try_into().unwrap();
    let n = r.mip_count()?;
    if n != author.len() {
        return Err(invalid("派生层数与作者不符"));
    }
    let mut mips = vector(n)?;
    for a in author {
        let width = r.u32()?;
        let height = r.u32()?;
        let bank = r.u32()?;
        if width != a.width || height != a.height {
            return Err(invalid("派生尺寸与作者不符"));
        }
        let record = super::reference(records, used, bank, BlobKind::Bytes)?;
        let bytes = u64::from(width)
            .div_ceil(4)
            .checked_mul(u64::from(height).div_ceil(4))
            .and_then(|n| n.checked_mul(16));
        if bytes != Some(record.length) {
            return Err(invalid("BC7块长度不符"));
        }
        mips.push(WireMip {
            width,
            height,
            bank,
        });
    }
    Ok(Some(WireBc7Chain {
        owner,
        author: author_digest,
        profile,
        encoded,
        mips,
    }))
}
pub(super) fn write(
    w: &mut Writer,
    chain: Option<&Arc<CookedBc7Chain>>,
    banks: &SourceBanks<'_>,
) -> Result<(), Error> {
    w.boolean(chain.is_some())?;
    let Some(chain) = chain else {
        return Ok(());
    };
    w.u32(banks.chain(chain)?)?;
    w.bytes(&chain.author_mips_digest)?;
    w.bytes(&chain.encoder_profile_fingerprint)?;
    w.bytes(&chain.encoded_payload_digest)?;
    w.u32(chain.mips.len() as u32)?;
    for m in &chain.mips {
        w.u32(m.width)?;
        w.u32(m.height)?;
        w.u32(banks.bytes(&m.blocks)?)?;
    }
    Ok(())
}
/// wire引用和全局payload费用已经闭合；摘要算法只调用资产单权威。
pub(in crate::production::asset_package) fn validate_all(
    textures: &[WireTexture],
    records: &[BlobRecord],
    payload: &[u8],
) -> Result<(), Error> {
    let mut owners: Vec<&WireBc7Chain> = vector(textures.len())?;
    let mut authors = HashSet::new();
    for texture in textures {
        let Some(chain) = &texture.cooked else {
            continue;
        };
        let id = usize::try_from(chain.owner).map_err(|_| Error::AllocationFailed)?;
        let first_owner = id == owners.len();
        if first_owner {
            owners.push(chain);
        } else if owners.get(id).is_none_or(|existing| *existing != chain) {
            return Err(invalid("链owner不连续或重复owner引用不同内容"));
        }
        // read已逐引用验kind/address；借用切片不创建大型Arc。
        let mut raw_ids = vector(texture.mips.len())?;
        raw_ids.extend(texture.mips.iter().map(|m| m.bank));
        let key = (chain.owner, texture.srgb, raw_ids);
        if !authors.contains(&key) {
            let author =
                xor_asset::author_digest(texture.srgb, slices(&texture.mips, records, payload)?)
                    .map_err(|e| Error::invalid("BC7", &texture.key, e))?;
            if chain.author != author {
                return Err(invalid("派生作者摘要不匹配"));
            }
            authors
                .try_reserve(1)
                .map_err(|_| Error::AllocationFailed)?;
            authors.insert(key);
        }
        if first_owner {
            let encoded =
                xor_asset::encoded_payload_digest_from_mips(slices(&chain.mips, records, payload)?)
                    .map_err(|e| Error::invalid("BC7", &texture.key, e))?;
            if chain.encoded != encoded {
                return Err(invalid("派生块摘要不匹配"));
            }
        }
    }
    Ok(())
}
type BorrowedMip<'a> = (u32, u32, &'a [u8]);
fn slices<'a>(
    mips: &[WireMip],
    records: &[BlobRecord],
    payload: &'a [u8],
) -> Result<Vec<BorrowedMip<'a>>, Error> {
    let mut result = vector(mips.len())?;
    for m in mips {
        let record = records
            .get(m.bank as usize)
            .ok_or_else(|| invalid("bank引用越界"))?;
        result.push((m.width, m.height, record.slice(payload)?));
    }
    Ok(result)
}
pub(in crate::production::asset_package) struct DecodedChains(Vec<Arc<CookedBc7Chain>>);
impl DecodedChains {
    pub fn new() -> Self {
        Self(Vec::new())
    }
    pub(super) fn resolve(
        &mut self,
        chain: Option<WireBc7Chain>,
        banks: &DecodedBanks,
    ) -> Result<Option<Arc<CookedBc7Chain>>, Error> {
        let Some(chain) = chain else {
            return Ok(None);
        };
        if let Some(existing) = self.0.get(chain.owner as usize) {
            return Ok(Some(existing.clone()));
        }
        if chain.owner as usize != self.0.len() {
            return Err(invalid("链owner不连续"));
        }
        let mut mips = vector(chain.mips.len())?;
        for m in chain.mips {
            mips.push(Bc7Mip {
                width: m.width,
                height: m.height,
                blocks: banks.bytes(m.bank)?,
            });
        }
        let value = Arc::new(CookedBc7Chain {
            author_mips_digest: chain.author,
            encoder_profile_fingerprint: chain.profile,
            encoded_payload_digest: chain.encoded,
            mips,
        });
        self.0.try_reserve(1).map_err(|_| Error::AllocationFailed)?;
        self.0.push(value.clone());
        Ok(Some(value))
    }
}
fn invalid(reason: &'static str) -> Error {
    Error::invalid("BC7", "", reason)
}
