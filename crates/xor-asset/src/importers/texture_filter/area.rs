//! 整数交叠足迹包括NPOT末边；输出工作层不经过RGBA8再量化。
use crate::importers::texture_mip::TextureMipRecipe;
use xor_base::{XorError, XorResult};
pub(super) fn filter(
    source: [u32; 2],
    target: [u32; 2],
    recipe: TextureMipRecipe,
    read: impl Fn(u32, u32) -> XorResult<[f64; 4]>,
) -> XorResult<Vec<[f64; 4]>> {
    let count = u64::from(target[0])
        .checked_mul(target[1].into())
        .and_then(|n| usize::try_from(n).ok())
        .ok_or_else(|| XorError::message("mip 像素容量溢出"))?;
    let mut output = Vec::new();
    output
        .try_reserve_exact(count)
        .map_err(|e| XorError::message(format!("mip 工作层分配失败: {e}")))?;
    let denominator = u64::from(source[0])
        .checked_mul(source[1].into())
        .ok_or_else(|| XorError::message("面积权重分母溢出"))?;
    for y in 0..target[1] {
        let yr = span(y, source[1], target[1])?;
        for x in 0..target[0] {
            let xr = span(x, source[0], target[0])?;
            let mut sum = [0.0; 4];
            let mut total = 0u64;
            for sy in yr.0..yr.1 {
                let wy = overlap(y, sy, source[1], target[1])?;
                for sx in xr.0..xr.1 {
                    let wx = overlap(x, sx, source[0], target[0])?;
                    let weight = wx.checked_mul(wy).ok_or_else(weight_error)?;
                    total = total.checked_add(weight).ok_or_else(weight_error)?;
                    let pixel = read(sx, sy)?;
                    for (channel, value) in sum.iter_mut().zip(pixel) {
                        *channel += value * weight as f64;
                    }
                }
            }
            if total != denominator || total == 0 {
                return Err(weight_error());
            }
            for channel in &mut sum {
                *channel /= total as f64;
            }
            if matches!(recipe, TextureMipRecipe::TangentNormal { .. }) {
                sum = super::normal::normalize(sum)?;
            }
            if sum.iter().any(|n| !n.is_finite()) {
                return Err(XorError::message("mip 工作值非有限"));
            }
            output.push(sum);
        }
    }
    Ok(output)
}
pub(in crate::importers) fn span(output: u32, source: u32, target: u32) -> XorResult<(u32, u32)> {
    let start = u64::from(output)
        .checked_mul(source.into())
        .ok_or_else(weight_error)?;
    let end = u64::from(output)
        .checked_add(1)
        .and_then(|n| n.checked_mul(source.into()))
        .ok_or_else(weight_error)?;
    Ok((
        (start / u64::from(target)) as u32,
        end.div_ceil(target.into()) as u32,
    ))
}
pub(in crate::importers) fn overlap(
    output: u32,
    pixel: u32,
    source: u32,
    target: u32,
) -> XorResult<u64> {
    let a = u64::from(output)
        .checked_mul(source.into())
        .ok_or_else(weight_error)?;
    let b = u64::from(output)
        .checked_add(1)
        .and_then(|n| n.checked_mul(source.into()))
        .ok_or_else(weight_error)?;
    let c = u64::from(pixel)
        .checked_mul(target.into())
        .ok_or_else(weight_error)?;
    let d = u64::from(pixel)
        .checked_add(1)
        .and_then(|n| n.checked_mul(target.into()))
        .ok_or_else(weight_error)?;
    Ok(b.min(d).saturating_sub(a.max(c)))
}
fn weight_error() -> XorError {
    XorError::message("mip 整数面积权重溢出或足迹不完整")
}
