use xor_base::{XorError, XorResult};

pub(crate) const MAX_BYTES: u64 = 1 << 30;

pub(crate) fn byte_len(width: u32, height: u32, compressed: bool) -> XorResult<u64> {
    if width == 0 || height == 0 {
        return Err(XorError::message("纹理尺寸不能为零"));
    }
    let (w, h, unit) = if compressed {
        (
            u64::from(width).div_ceil(4),
            u64::from(height).div_ceil(4),
            16,
        )
    } else {
        (u64::from(width), u64::from(height), 4)
    };
    w.checked_mul(h)
        .and_then(|n| n.checked_mul(unit))
        .filter(|n| *n <= MAX_BYTES)
        .ok_or_else(|| XorError::message("纹理单层长度溢出或超过 1GiB"))
}

/// 同时适用于作者 RGBA 与 BC7；拒绝冗余 1×1 层和非连续层。
pub(crate) fn check_chain(
    mips: impl IntoIterator<Item = (u32, u32, usize)>,
    compressed: bool,
) -> XorResult<u64> {
    let mut expected = None;
    let mut count = 0u32;
    let mut levels = 0u32;
    let mut total = 0u64;
    for (width, height, bytes) in mips {
        count += 1;
        if count > 32 {
            return Err(XorError::message("纹理 mip 数量超过 32"));
        }
        if let Some((w, h)) = expected {
            if (width, height) != (w, h) {
                return Err(XorError::message("纹理 mip 尺寸不符合减半规则"));
            }
        } else {
            levels = 32 - width.max(height).leading_zeros();
        }
        if count > levels || bytes as u64 != byte_len(width, height, compressed)? {
            return Err(XorError::message("纹理 mip 层数或数据长度错误"));
        }
        total = total
            .checked_add(bytes as u64)
            .filter(|n| *n <= MAX_BYTES)
            .ok_or_else(|| XorError::message("纹理完整链超过 1GiB"))?;
        expected = Some(((width / 2).max(1), (height / 2).max(1)));
    }
    if count == 0 {
        return Err(XorError::message("纹理载荷缺少 mip"));
    }
    Ok(total)
}

pub(crate) fn author_slices<'a>(
    mips: impl IntoIterator<Item = (u32, u32, &'a [u8])>,
) -> XorResult<Vec<(u32, u32, &'a [u8])>> {
    let mut borrowed = Vec::with_capacity(32);
    for mip in mips {
        if borrowed.len() == 32 {
            return Err(XorError::message("作者 mip 数量超过 32"));
        }
        borrowed.push(mip);
    }
    check_chain(borrowed.iter().map(|(w, h, b)| (*w, *h, b.len())), false)?;
    Ok(borrowed)
}
