//! 固定image0.25.5的Legacy顺序Lanczos存活集合；不改变滤波或作者wire。
use super::plan::{add, error, mul};
use xor_base::XorResult;

pub(super) fn peak(
    source: [u32; 2],
    base: [u32; 2],
    first_resize: bool,
    generate_mipmaps: bool,
) -> XorResult<u64> {
    let source_bytes = rgba(source)?;
    let base_bytes = rgba(base)?;
    let mut peak = if first_resize {
        add(source_bytes, resize_buffers(source, base)?)?
    } else {
        source_bytes
    };
    // generate_mipmaps借data，调用者base Vec在整个生成/发布期间仍存活。
    // 不生成mip则vec![data]转移所有权，不能再计一份调用者base。
    let caller_base = if generate_mipmaps { base_bytes } else { 0 };
    let mut stored = base_bytes;
    let mut current = base;
    if generate_mipmaps {
        while current != [1, 1] {
            let next = [(current[0] / 2).max(1), (current[1] / 2).max(1)];
            // 原generate_mipmaps clone当前输入；prefix包含此前所有已存mip。
            let step = add(
                add(caller_base, stored)?,
                add(rgba(current)?, resize_buffers(current, next)?)?,
            )?;
            peak = peak.max(step);
            stored = add(stored, rgba(next)?)?;
            current = next;
        }
    }
    // 原TexturePayload::new逐层Vec→Arc：全部层+最大单层旧Vec/新Arc同活。
    peak = peak.max(add(add(caller_base, stored)?, base_bytes)?);
    // 原4KiB保守目录/Box/固定scratch保持，不能冒称分配器或decoder内部RSS。
    add(peak, 4096)
}

fn rgba(size: [u32; 2]) -> XorResult<u64> {
    if size.contains(&0) {
        return Err(error("Legacy尺寸不能为零"));
    }
    mul(mul(size[0].into(), size[1].into())?, 4)
}

fn resize_buffers(source: [u32; 2], target: [u32; 2]) -> XorResult<u64> {
    let output = rgba(target)?;
    if source == target {
        // image resize的同尺寸分支只copy RGBA，没有浮点中间或采样权重。
        return Ok(output);
    }
    // image0.25.5先vertical_sample：宽仍是source.w、高为target.h，4×f32。
    // horizontal_sample期间此tmp与最终RGBA8 output同时存活；两个ws不共存。
    let intermediate = mul(mul(source[0].into(), target[1].into())?, 16)?;
    // 每条ws长度<=原轴；Rust1.98 RawVec push以2倍增长、f32首容量4。
    // 12×max(axis,4)覆盖realloc时旧+新容量，不能只按最后len免费计算。
    let weights = mul(u64::from(source[0].max(source[1]).max(4)), 12)?;
    add(intermediate, add(output, weights)?)
}

#[cfg(test)]
mod tests;
