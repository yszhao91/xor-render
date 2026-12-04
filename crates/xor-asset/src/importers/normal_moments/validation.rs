//! 固定范围/目录/摘要和半浮误差PSD边界；广分布、相消是合法源。
use super::{
    NormalMomentChain, NormalMomentProvenance, NORMAL_MOMENT_HALF_ERROR as E,
    NORMAL_MOMENT_PSD_ERROR as PSD,
};
use crate::{TextureMipProvenance, TextureMipRecipe};
use xor_base::{XorError, XorResult};
pub(super) fn byte_len(width: u32, height: u32) -> XorResult<u64> {
    if width == 0 || height == 0 {
        return Err(invalid("法线矩尺寸不能为0"));
    }
    u64::from(width)
        .checked_mul(height.into())
        .and_then(|n| n.checked_mul(8))
        .filter(|n| *n <= 1 << 30)
        .ok_or_else(|| invalid("法线矩plane超过1GiB或溢出"))
}
pub(super) fn source_byte_len(extent: [u32; 2]) -> XorResult<u64> {
    if extent.contains(&0) {
        return Err(invalid("法线矩原源尺寸不能为0"));
    }
    u64::from(extent[0])
        .checked_mul(extent[1].into())
        .and_then(|n| n.checked_mul(4))
        .filter(|n| *n <= 1 << 30)
        .ok_or_else(|| invalid("法线矩原源RGBA超过1GiB或溢出"))
}
pub(super) fn provenance(value: &NormalMomentProvenance) -> XorResult<()> {
    if value.version != 1 || value.algorithm_fingerprint != super::digest::fingerprint() {
        return Err(invalid("法线矩版本或算法fingerprint未知"));
    }
    source_byte_len(value.source_extent)?;
    super::NormalMomentFlags::from_bits(value.flags.bits())?;
    Ok(())
}
pub(super) fn owned(chain: &NormalMomentChain) -> XorResult<()> {
    provenance(&chain.provenance)?;
    slices(
        &chain.provenance,
        chain.mips.iter().map(|m| {
            (
                m.width,
                m.height,
                [m.mean_qxx.as_ref(), m.qyy_cross.as_ref()],
            )
        }),
    )
}
pub(super) fn slices<'a>(
    proof: &NormalMomentProvenance,
    mips: impl IntoIterator<Item = (u32, u32, [&'a [u8]; 2])>,
) -> XorResult<()> {
    provenance(proof)?;
    let mut borrowed = Vec::new();
    borrowed
        .try_reserve_exact(32)
        .map_err(|e| invalid(&format!("法线矩目录分配失败:{e}")))?;
    let mut previous = None;
    let mut bytes = 0u64;
    for (width, height, planes) in mips {
        if borrowed.len() == 32 || previous.is_some_and(|p| p != [width, height]) {
            return Err(invalid("法线矩mip层数或逐级减半目录无效"));
        }
        if borrowed.is_empty()
            && (width > proof.source_extent[0] || height > proof.source_extent[1])
        {
            return Err(invalid("法线矩base超过原源尺寸"));
        }
        let len = byte_len(width, height)?;
        for plane in planes {
            if plane.len() as u64 != len {
                return Err(invalid("法线矩plane字节数不匹配"));
            }
            bytes = bytes
                .checked_add(len)
                .filter(|n| *n <= 1 << 30)
                .ok_or_else(|| invalid("法线矩联合容量超限"))?;
        }
        for (a, b) in planes[0]
            .as_chunks::<8>()
            .0
            .iter()
            .zip(planes[1].as_chunks::<8>().0)
        {
            let mut values = [0.0; 8];
            for (index, word) in a
                .as_chunks::<2>()
                .0
                .iter()
                .chain(b.as_chunks::<2>().0)
                .enumerate()
            {
                values[index] = super::half::decode(u16::from_le_bytes(*word))?;
            }
            texel(values)?;
        }
        previous = Some([(width / 2).max(1), (height / 2).max(1)]);
        if width == 1 && height == 1 {
            previous = Some([0, 0]);
        }
        borrowed.push((width, height, planes));
    }
    if borrowed.is_empty() {
        return Err(invalid("法线矩缺mip"));
    }
    if super::digest::moments(proof, borrowed) != proof.moments_digest {
        return Err(invalid("法线矩载荷或来源摘要不匹配"));
    }
    Ok(())
}
fn texel(v: [f64; 8]) -> XorResult<()> {
    if v.iter().any(|x| x.abs() > 1.0)
        || !(0.0..=1.0).contains(&v[3])
        || !(0.0..=1.0).contains(&v[4])
    {
        return Err(invalid("法线矩分量超出单位方向矩范围"));
    }
    let m = [v[0], v[1], v[2]];
    if m.iter().map(|x| x * x).sum::<f64>() > 1.0 + 6.0 * E + 3.0 * E * E {
        return Err(invalid("法线矩均值超过半浮单位球误差界"));
    }
    let mut c = [
        [v[3], v[5], v[6]],
        [v[5], v[4], v[7]],
        [v[6], v[7], 1.0 - v[3] - v[4]],
    ];
    for i in 0..3 {
        for j in 0..3 {
            c[i][j] -= m[i] * m[j];
        }
        c[i][i] += PSD;
    }
    // ΔC行和≤10E+3E²，加入该界后真正PSD源应通过全部主子式。
    if (0..3).any(|i| c[i][i] < 0.0) {
        return Err(invalid("法线矩协方差超过量化PSD误差界"));
    }
    for (i, j) in [(0, 1), (0, 2), (1, 2)] {
        if c[i][i] * c[j][j] - c[i][j] * c[i][j] < -1e-12 {
            return Err(invalid("法线矩二阶子式无效"));
        }
    }
    let determinant = c[0][0] * (c[1][1] * c[2][2] - c[1][2] * c[2][1])
        - c[0][1] * (c[1][0] * c[2][2] - c[1][2] * c[2][0])
        + c[0][2] * (c[1][0] * c[2][1] - c[1][1] * c[2][0]);
    if determinant < -1e-12 {
        return Err(invalid("法线矩三阶子式无效"));
    }
    Ok(())
}
pub(super) fn against_author<'a>(
    proof: &NormalMomentProvenance,
    extents: impl IntoIterator<Item = (u32, u32)>,
    srgb: bool,
    recipe: Option<TextureMipProvenance>,
    author: impl IntoIterator<Item = (u32, u32, &'a [u8])>,
) -> XorResult<()> {
    let Some(recipe) = recipe else {
        return Err(invalid("法线矩必须配对显式作者法线来源"));
    };
    recipe.validate(srgb)?;
    if srgb
        || recipe.recipe()
            != (TextureMipRecipe::TangentNormal {
                source_y: proof.source_y,
            })
    {
        return Err(invalid("法线矩与作者色彩或Y来源不匹配"));
    }
    let mut borrowed = Vec::new();
    borrowed
        .try_reserve_exact(32)
        .map_err(|e| invalid(&format!("作者目录分配失败:{e}")))?;
    for mip in author {
        if borrowed.len() == 32 {
            return Err(invalid("作者目录超过32"));
        }
        borrowed.push(mip);
    }
    if extents.into_iter().ne(borrowed.iter().map(|m| (m.0, m.1))) {
        return Err(invalid("法线矩和作者mip目录不匹配"));
    }
    if crate::author_digest(srgb, borrowed)? != proof.author_mips_digest {
        return Err(invalid("法线矩作者摘要不匹配"));
    }
    Ok(())
}
fn invalid(reason: &str) -> XorError {
    XorError::message(reason)
}
