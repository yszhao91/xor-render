//! 唯一相对粗级拓扑；各块保留逐级、逐接缝的虚拟展开地址。
use super::{
    topology,
    validation::{error, joint, reserve},
    TerrainGridSettings,
};
use std::ops::Range;
use xor_base::XorResult;

pub(super) struct Templates {
    pub indices: Vec<u32>,
    pub ranges: Vec<Range<u32>>,
    pub expanded_count: u32,
}

/// 单份模板索引的预留上界，供来源构建时核算CPU容量。
pub(super) fn maximum_words(settings: TerrainGridSettings) -> XorResult<u64> {
    settings.validate().map_err(|e| error(&e.to_string()))?;
    (1..=settings.maximum_level()).try_fold(0_u64, |count, level| {
        topology::maximum_indices(settings.chunk_cells, level)
            .checked_mul(16)
            .and_then(|words| count.checked_add(words))
            .ok_or_else(|| error("地形共享模板容量溢出"))
    })
}

pub(super) fn range_bytes(settings: TerrainGridSettings) -> u64 {
    u64::from(settings.maximum_level()) * 16 * std::mem::size_of::<Range<u32>>() as u64
}

/// 沿原 level/mask 次序生成一次；没有整图绝对索引 Vec。
pub(super) fn build(
    width: u32,
    patch_count: u32,
    settings: TerrainGridSettings,
    limit: u64,
) -> XorResult<Templates> {
    let maximum = maximum_words(settings)?;
    if width <= settings.chunk_cells || patch_count == 0 {
        return Err(error("共享模板来源行跨度或 patch 计数无效"));
    }
    // 冷调用者已核完整fine顶点域；模板的最后一行同样不能超u32地址。
    width
        .checked_mul(settings.chunk_cells)
        .and_then(|n| n.checked_add(settings.chunk_cells))
        .ok_or_else(|| error("共享模板行跨度超过 u32 顶点域"))?;
    joint([maximum * 4, range_bytes(settings)], limit)?;
    let mut indices = Vec::new();
    let mut ranges = Vec::new();
    reserve(&mut indices, maximum, limit)?;
    reserve(&mut ranges, u64::from(settings.maximum_level()) * 16, limit)?;
    joint(
        [
            indices.capacity() as u64 * 4,
            ranges.capacity() as u64 * std::mem::size_of::<Range<u32>>() as u64,
        ],
        limit,
    )?;
    for level in 1..=settings.maximum_level() {
        for mask in 0..16 {
            let start = u32::try_from(indices.len()).map_err(|_| error("地形模板地址超过 u32"))?;
            topology::indices(
                width,
                [0, 0],
                settings.chunk_cells,
                level,
                mask,
                &mut indices,
            );
            let end = u32::try_from(indices.len()).map_err(|_| error("地形模板地址超过 u32"))?;
            ranges.push(start..end);
        }
    }
    let words = u32::try_from(indices.len()).map_err(|_| error("地形模板数超过 u32"))?;
    let expanded_count = words
        .checked_mul(patch_count)
        .ok_or_else(|| error("地形实际展开 IB 地址超过 u32"))?;
    Ok(Templates {
        indices,
        ranges,
        expanded_count,
    })
}
