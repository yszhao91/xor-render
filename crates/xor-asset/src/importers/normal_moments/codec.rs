//! XORTEX13尾段的借用预检；完整版本/数值/摘要配对后才复制实际大载荷。
use super::{NormalMomentChain, NormalMomentFlags, NormalMomentMip, NormalMomentProvenance};
use crate::importers::texture_payload::codec::reader::Cursor;
use crate::{TextureMipProvenance, TextureNormalY};
use xor_base::{XorError, XorResult};
pub(in crate::importers) struct BorrowedChain<'a> {
    provenance: NormalMomentProvenance,
    mips: Vec<(u32, u32, [&'a [u8]; 2])>,
}
impl BorrowedChain<'_> {
    pub(super) fn logical_bytes(&self) -> XorResult<u64> {
        self.mips.iter().try_fold(0u64, |total, m| {
            total
                .checked_add(m.2[0].len() as u64)
                .and_then(|n| n.checked_add(m.2[1].len() as u64))
                .ok_or_else(|| XorError::message("法线矩借用容量溢出"))
        })
    }
    pub(super) fn against_author<'a>(
        &self,
        srgb: bool,
        recipe: Option<TextureMipProvenance>,
        author: impl IntoIterator<Item = (u32, u32, &'a [u8])>,
    ) -> XorResult<()> {
        super::validation::against_author(
            &self.provenance,
            self.mips.iter().map(|m| (m.0, m.1)),
            srgb,
            recipe,
            author,
        )
    }
    /// 仅指向源wire；最大单面copy与最终Arc会短暂共同存活。
    pub(in crate::importers) fn max_copy_bytes(&self) -> u64 {
        self.mips
            .iter()
            .flat_map(|m| m.2)
            .map(|p| p.len() as u64)
            .max()
            .unwrap_or(0)
    }
    pub(in crate::importers) fn into_owned(self) -> XorResult<NormalMomentChain> {
        let mut mips = Vec::new();
        mips.try_reserve_exact(self.mips.len())
            .map_err(allocation_error)?;
        for (width, height, [a, b]) in self.mips {
            mips.push(NormalMomentMip {
                width,
                height,
                mean_qxx: crate::importers::texture_payload::codec::reader::copy_arc(a)?,
                qyy_cross: crate::importers::texture_payload::codec::reader::copy_arc(b)?,
            });
        }
        Ok(NormalMomentChain {
            provenance: self.provenance,
            mips,
        })
    }
}
pub(in crate::importers) fn read<'a>(
    cursor: &mut Cursor<'a>,
    srgb: bool,
    recipe: Option<TextureMipProvenance>,
    author: &[(u32, u32, &[u8])],
) -> XorResult<BorrowedChain<'a>> {
    let chain = read_unpaired(cursor)?;
    chain.against_author(srgb, recipe, author.iter().copied())?;
    Ok(chain)
}
pub(super) fn read_unpaired<'a>(cursor: &mut Cursor<'a>) -> XorResult<BorrowedChain<'a>> {
    let version = cursor.u16()?;
    let source_extent = [cursor.u32()?, cursor.u32()?];
    let source_y = match cursor.u8()? {
        0 => TextureNormalY::Positive,
        1 => TextureNormalY::Negative,
        _ => return Err(XorError::message("法线矩Y标签未知")),
    };
    let flags = NormalMomentFlags::from_bits(cursor.u8()?)?;
    let provenance = NormalMomentProvenance {
        version,
        source_extent,
        source_y,
        flags,
        source_digest: cursor.digest()?,
        author_mips_digest: cursor.digest()?,
        moments_digest: cursor.digest()?,
        algorithm_fingerprint: cursor.digest()?,
    };
    super::validation::provenance(&provenance)?;
    let count = cursor.u32()?;
    if count == 0 || count > 32 {
        return Err(XorError::message("法线矩wire层数无效"));
    }
    let mut mips = Vec::new();
    mips.try_reserve_exact(count as usize)
        .map_err(allocation_error)?;
    for _ in 0..count {
        let width = cursor.u32()?;
        let height = cursor.u32()?;
        let expected = super::validation::byte_len(width, height)?;
        let mut planes = [&[][..]; 2];
        for plane in &mut planes {
            let length = cursor.u64()?;
            if length != expected {
                return Err(XorError::message("法线矩wire面长度不匹配"));
            }
            let length =
                usize::try_from(length).map_err(|_| XorError::message("法线矩wire超过地址范围"))?;
            *plane = cursor.take(length)?;
        }
        mips.push((width, height, planes));
    }
    super::validation::slices(&provenance, mips.iter().copied())?;
    Ok(BorrowedChain { provenance, mips })
}
/// 外层Writer已联合reserve全原载荷+统计容量，这里不创建另一大编码副本。
pub(in crate::importers) fn write_into(output: &mut Vec<u8>, chain: &NormalMomentChain) {
    let p = &chain.provenance;
    output.extend_from_slice(&p.version.to_le_bytes());
    for size in p.source_extent {
        output.extend_from_slice(&size.to_le_bytes());
    }
    output.push(u8::from(p.source_y == TextureNormalY::Negative));
    output.push(p.flags.bits());
    for digest in [
        p.source_digest,
        p.author_mips_digest,
        p.moments_digest,
        p.algorithm_fingerprint,
    ] {
        output.extend_from_slice(&digest);
    }
    output.extend_from_slice(&(chain.mips.len() as u32).to_le_bytes());
    for mip in &chain.mips {
        output.extend_from_slice(&mip.width.to_le_bytes());
        output.extend_from_slice(&mip.height.to_le_bytes());
        for plane in [&mip.mean_qxx, &mip.qyy_cross] {
            output.extend_from_slice(&(plane.len() as u64).to_le_bytes());
            output.extend_from_slice(plane);
        }
    }
}
fn allocation_error(error: impl std::fmt::Display) -> XorError {
    XorError::message(format!("法线矩decode分配失败:{error}"))
}
