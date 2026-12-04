//! 首次大分配之前联合检查最坏实际数组和Vec→Arc转换并存，不声称allocator RSS。
use super::{
    templates,
    validation::{error, joint},
    TerrainGridSettings,
};
use xor_asset::HeightfieldPayload;
use xor_base::XorResult;
pub(super) fn preflight(
    source: &HeightfieldPayload,
    settings: TerrainGridSettings,
    limit: u64,
) -> XorResult<()> {
    let c = u64::from(settings.chunk_cells);
    let w = u64::from(source.width());
    let h = u64::from(source.height());
    // 所有模板加patch偏移后必须仍在原fine顶点u32域内；热展开只消费此证明。
    w.checked_mul(h)
        .filter(|n| *n <= u64::from(u32::MAX))
        .ok_or_else(|| error("地形fine顶点域超过 u32"))?;
    let patches = ((w - 1) / c)
        .checked_mul((h - 1) / c)
        .ok_or_else(|| error("地形patch容量溢出"))?;
    let words = templates::maximum_words(settings)?;
    let extra = words
        .checked_mul(4)
        .ok_or_else(|| error("地形模板字节溢出"))?;
    let fine = w
        .checked_mul(h)
        .and_then(|n| n.checked_mul(48))
        .and_then(|n| n.checked_add((w - 1) * (h - 1) * 24))
        .and_then(|n| n.checked_add(patches * c * (c + 1) * 16))
        .ok_or_else(|| error("地形fine几何容量溢出"))?;
    let directory = patches
        .checked_mul(
            std::mem::size_of::<super::TerrainPatch>() as u64
                + std::mem::size_of::<crate::production::RenderSubmesh>() as u64
                + u64::from(settings.maximum_level() + 1)
                    * (16 * std::mem::size_of::<super::TerrainGeometryChoice>() as u64 + 4),
        )
        .ok_or_else(|| error("地形冷目录容量溢出"))?;
    joint(
        [
            source.logical_bytes(),
            fine.checked_mul(2)
                .ok_or_else(|| error("地形fine峰值溢出"))?,
            extra
                .checked_mul(2)
                .ok_or_else(|| error("地形IB转换峰值溢出"))?,
            directory,
            templates::range_bytes(settings),
            (patches + 4) * (2 * std::mem::size_of::<usize>()) as u64,
        ],
        limit,
    )?;
    Ok(())
}
