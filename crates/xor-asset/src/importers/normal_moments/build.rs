//! 各级直接借原源足迹，f64累积m/Q后一次half量化；不保留大浮点源副本。
use super::{NormalMomentChain, NormalMomentFlags, NormalMomentMip, NormalMomentProvenance};
use crate::{TextureMipProvenance, TextureNormalY};
use std::sync::Arc;
use xor_base::{XorError, XorResult};

pub(in crate::importers) struct BuiltMoments {
    chain: NormalMomentChain,
}
impl BuiltMoments {
    pub(in crate::importers) fn finish<'a>(
        mut self,
        provenance: TextureMipProvenance,
        author: impl IntoIterator<Item = (u32, u32, &'a [u8])>,
    ) -> XorResult<NormalMomentChain> {
        let mut borrowed = Vec::new();
        borrowed.try_reserve_exact(32).map_err(allocation_error)?;
        for mip in author {
            if borrowed.len() == 32 {
                return Err(XorError::message("法线作者层数超过32"));
            }
            borrowed.push(mip);
        }
        self.chain.provenance.author_mips_digest =
            crate::author_digest(false, borrowed.iter().copied())?;
        self.chain.provenance.moments_digest = super::digest::moments(
            &self.chain.provenance,
            self.chain.mips.iter().map(|m| {
                (
                    m.width,
                    m.height,
                    [m.mean_qxx.as_ref(), m.qyy_cross.as_ref()],
                )
            }),
        );
        self.chain
            .validate_against_author(false, Some(provenance), borrowed)?;
        Ok(self.chain)
    }
}

/// bytes已由唯一作者链转换+Y；source_y只保留原来源，不再次翻绿通道。
pub(in crate::importers) fn build(
    bytes: &[u8],
    source: [u32; 2],
    extents: &[[u32; 2]],
    source_y: TextureNormalY,
) -> XorResult<BuiltMoments> {
    let expected = super::validation::source_byte_len(source)?;
    if bytes.len() as u64 != expected || extents.is_empty() || extents.len() > 32 {
        return Err(XorError::message("法线矩原源或目标目录无效"));
    }
    let mut positive = true;
    let mut negative = true;
    let mut degenerate = false;
    let first = &bytes[..3];
    let mut constant = true;
    for pixel in bytes.as_chunks::<4>().0 {
        positive &= pixel[2] > 127;
        negative &= pixel[2] < 128;
        constant &= &pixel[..3] == first;
        let raw = pixel[..3].iter().map(|v| f64::from(*v) / 255.0 * 2.0 - 1.0);
        degenerate |= raw.map(|v| v * v).sum::<f64>() <= 1e-24;
    }
    let mut flags = u8::from(positive)
        | u8::from(negative) << 1
        | u8::from(degenerate) << 2
        | u8::from(constant) << 4;
    let mut mips = Vec::new();
    mips.try_reserve_exact(extents.len())
        .map_err(allocation_error)?;
    let denominator = u64::from(source[0])
        .checked_mul(source[1].into())
        .ok_or_else(|| XorError::message("法线矩面积权分母溢出"))?;
    for &target in extents {
        if target.contains(&0) || target[0] > source[0] || target[1] > source[1] {
            return Err(XorError::message("法线矩目标足迹超出原源"));
        }
        let plane_len = usize::try_from(super::validation::byte_len(target[0], target[1])?)
            .map_err(|_| XorError::message("法线矩plane超过地址范围"))?;
        let mut planes = [Vec::new(), Vec::new()];
        for plane in &mut planes {
            plane
                .try_reserve_exact(plane_len)
                .map_err(allocation_error)?;
        }
        for y in 0..target[1] {
            let yr = super::super::texture_filter::area::span(y, source[1], target[1])?;
            for x in 0..target[0] {
                let xr = super::super::texture_filter::area::span(x, source[0], target[0])?;
                let mut sum = [0.0; 8];
                let mut total = 0u64;
                for sy in yr.0..yr.1 {
                    let wy =
                        super::super::texture_filter::area::overlap(y, sy, source[1], target[1])?;
                    for sx in xr.0..xr.1 {
                        let wx = super::super::texture_filter::area::overlap(
                            x, sx, source[0], target[0],
                        )?;
                        let weight = wx.checked_mul(wy).ok_or_else(weight_error)?;
                        total = total.checked_add(weight).ok_or_else(weight_error)?;
                        let i = (u64::from(sy) * u64::from(source[0]) + u64::from(sx)) as usize * 4;
                        let n = super::super::texture_filter::decode_normal(
                            bytes[i..i + 4].try_into().expect("已核原源RGBA"),
                        )?;
                        let values = [
                            n[0],
                            n[1],
                            n[2],
                            n[0] * n[0],
                            n[1] * n[1],
                            n[0] * n[1],
                            n[0] * n[2],
                            n[1] * n[2],
                        ];
                        for (sum, value) in sum.iter_mut().zip(values) {
                            *sum += value * weight as f64;
                        }
                    }
                }
                if total != denominator || total == 0 {
                    return Err(weight_error());
                }
                for value in &mut sum {
                    *value /= total as f64;
                }
                if sum[..3].iter().map(|v| v * v).sum::<f64>() < 0.25 {
                    flags |= 8;
                }
                for (index, value) in sum.into_iter().enumerate() {
                    planes[index / 4].extend_from_slice(&super::half::encode(value)?.to_le_bytes());
                }
            }
        }
        let [a, b] = planes;
        mips.push(NormalMomentMip {
            width: target[0],
            height: target[1],
            mean_qxx: Arc::from(a),
            qyy_cross: Arc::from(b),
        });
    }
    Ok(BuiltMoments {
        chain: NormalMomentChain {
            mips,
            provenance: NormalMomentProvenance {
                version: 1,
                source_extent: source,
                source_y,
                flags: NormalMomentFlags::from_bits(flags)?,
                source_digest: super::digest::source(source, bytes),
                author_mips_digest: [0; 32],
                moments_digest: [0; 32],
                algorithm_fingerprint: super::digest::fingerprint(),
            },
        },
    })
}
fn allocation_error(error: impl std::fmt::Display) -> XorError {
    XorError::message(format!("法线矩fallible分配失败:{error}"))
}
fn weight_error() -> XorError {
    XorError::message("法线矩面积权溢出或足迹不完整")
}
