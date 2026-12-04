//! 所有optional标签、作者/派生长度及摘要先在借用字节上验证。
use super::*;
struct Plan<'a> {
    srgb: bool,
    mip_provenance: Option<TextureMipProvenance>,
    author: Mips<'a>,
    derived: Option<Derived<'a>>,
    statistics: Option<crate::importers::normal_moments::BorrowedChain<'a>>,
}
fn plan(bytes: &[u8]) -> XorResult<Plan<'_>> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err(XorError::message("纹理联合载荷超过1GiB"));
    }
    let mut cursor = Cursor::new(bytes);
    let magic = cursor.take(8)?;
    if magic != LEGACY && magic != BC7 && magic != QUALITY && magic != MOMENTS {
        return Err(XorError::message("纹理载荷魔数或版本不受支持"));
    }
    let srgb = boolean(&mut cursor)?;
    let quality = magic == QUALITY || magic == MOMENTS;
    let mip_provenance = if quality && boolean(&mut cursor)? {
        let version = cursor.u16()?;
        let tag = cursor.u8()?;
        let value = if version == 3 {
            TextureMipProvenance::from_wire_probability(version, tag, cursor.u32()?, cursor.u32()?)?
        } else if version == 2 {
            TextureMipProvenance::from_wire_coverage(version, tag, cursor.u32()?, cursor.u32()?)?
        } else {
            TextureMipProvenance::from_wire(version, tag)?
        };
        value.validate(srgb)?;
        Some(value)
    } else {
        None
    };
    let author = read_mips(&mut cursor, false)?;
    let has_bc7 = magic == BC7 || (quality && boolean(&mut cursor)?);
    let derived = if has_bc7 {
        Some(read_derived(&mut cursor, srgb, &author)?)
    } else {
        None
    };
    let statistics = if magic == MOMENTS {
        Some(crate::importers::normal_moments::read(
            &mut cursor,
            srgb,
            mip_provenance,
            &author,
        )?)
    } else {
        None
    };
    if let Some(statistics) = &statistics {
        // 新13的wire、最终payload与最大单面fallible copy全活；旧版本准入不变。
        crate::importers::normal_moments::check_decode_peak(
            bytes.len() as u64,
            statistics.max_copy_bytes(),
        )?;
    }
    if cursor.remaining() != 0 {
        return Err(XorError::message("纹理载荷包含未识别的尾部数据"));
    }
    Ok(Plan {
        srgb,
        mip_provenance,
        author,
        derived,
        statistics,
    })
}
pub(super) fn validate_encoded(bytes: &[u8]) -> XorResult<()> {
    plan(bytes).map(|_| ())
}
pub(super) fn encoded_mip_provenance(bytes: &[u8]) -> XorResult<Option<TextureMipProvenance>> {
    plan(bytes).map(|p| p.mip_provenance)
}
pub(super) fn decode(bytes: &[u8]) -> XorResult<TexturePayload> {
    let Plan {
        srgb,
        mip_provenance,
        author,
        derived,
        statistics,
    } = plan(bytes)?;
    let copy = |bytes: &[u8]| {
        if statistics.is_some() {
            super::reader::copy_arc(bytes)
        } else {
            // 原10/11/12沿原Arc一次copy；新13才消费已joint收费的fallible临时副本。
            Ok(Arc::from(bytes))
        }
    };
    let cooked_bc7 = derived
        .map(
            |(author_mips_digest, encoder_profile_fingerprint, encoded_payload_digest, mips)| {
                let mut owned = Vec::new();
                owned
                    .try_reserve_exact(mips.len())
                    .map_err(|e| XorError::message(format!("BC7目录分配失败:{e}")))?;
                for (width, height, blocks) in mips {
                    owned.push(Bc7Mip {
                        width,
                        height,
                        blocks: copy(blocks)?,
                    });
                }
                Ok::<_, XorError>(Arc::new(CookedBc7Chain {
                    author_mips_digest,
                    encoder_profile_fingerprint,
                    encoded_payload_digest,
                    mips: owned,
                }))
            },
        )
        .transpose()?;
    let mut mips = Vec::new();
    mips.try_reserve_exact(author.len())
        .map_err(|e| XorError::message(format!("纹理作者目录分配失败:{e}")))?;
    for (width, height, rgba) in author {
        mips.push(TextureMipPayload {
            width,
            height,
            rgba8: copy(rgba)?,
        });
    }
    Ok(TexturePayload {
        srgb,
        mip_provenance,
        cooked_bc7,
        normal_statistics: statistics
            .map(|s| s.into_owned().map(Arc::new))
            .transpose()?,
        mips,
    })
}
type Mips<'a> = Vec<(u32, u32, &'a [u8])>;
type Derived<'a> = ([u8; 32], [u8; 32], [u8; 32], Mips<'a>);
fn read_derived<'a>(
    cursor: &mut Cursor<'a>,
    srgb: bool,
    author: &[(u32, u32, &[u8])],
) -> XorResult<Derived<'a>> {
    let source = cursor.digest()?;
    let profile = cursor.digest()?;
    let blocks = cursor.digest()?;
    let mips = read_mips(cursor, true)?;
    if author.len() != mips.len()
        || author
            .iter()
            .zip(&mips)
            .any(|(a, b)| (a.0, a.1) != (b.0, b.1))
    {
        return Err(XorError::message("纹理BC7与作者目录不一致"));
    }
    if crate::author_digest(srgb, author.iter().copied())? != source {
        return Err(XorError::message("纹理BC7作者摘要不匹配"));
    }
    if crate::encoded_payload_digest_from_mips(mips.iter().copied())? != blocks {
        return Err(XorError::message("纹理BC7块摘要不匹配"));
    }
    Ok((source, profile, blocks, mips))
}
fn read_mips<'a>(cursor: &mut Cursor<'a>, compressed: bool) -> XorResult<Mips<'a>> {
    let count = cursor.u32()?;
    if count == 0 || count > 32 {
        return Err(XorError::message("纹理mip数量无效"));
    }
    let mut mips = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let w = cursor.u32()?;
        let h = cursor.u32()?;
        let len = cursor.u64()?;
        if len != byte_len(w, h, compressed)? {
            return Err(XorError::message("纹理mip字节长度错误"));
        }
        let len = usize::try_from(len).map_err(|_| XorError::message("纹理长度超过地址范围"))?;
        mips.push((w, h, cursor.take(len)?));
    }
    check_chain(mips.iter().map(|(w, h, b)| (*w, *h, b.len())), compressed)?;
    Ok(mips)
}
fn boolean(cursor: &mut Cursor<'_>) -> XorResult<bool> {
    match cursor.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(XorError::message("纹理wire标签不是布尔值")),
    }
}
