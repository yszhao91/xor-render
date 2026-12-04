//! 原账本中的统计目录闭包；不创建第二作者纹理权威或额外预算。
use super::*;
pub(super) fn counts(
    assets: &RenderAssetSnapshot,
    limits: Limits,
    mips: &mut u64,
) -> Result<(), Error> {
    for pair in &assets.normal_statistics {
        limit("单统计链mip数", pair.chain.mips.len() as u64, 32)?;
        let references = (pair.chain.mips.len() as u64)
            .checked_mul(2)
            .ok_or_else(|| Error::invalid("法线矩", &pair.texture_key, "mip引用溢出"))?;
        add(
            "mip引用数",
            mips,
            references,
            limits.max_mip_references.into(),
        )?;
    }
    Ok(())
}
pub(super) fn data(
    assets: &RenderAssetSnapshot,
    limits: Limits,
    strings: &mut u64,
    mips: &mut u64,
) -> Result<(), Error> {
    if assets.normal_statistics.is_empty() {
        return Ok(());
    }
    counts(assets, limits, mips)?;
    let mut authors = std::collections::HashMap::new();
    authors
        .try_reserve(assets.textures.len())
        .map_err(|_| Error::AllocationFailed)?;
    for texture in &assets.textures {
        authors.insert(texture.key.as_str(), texture);
    }
    let mut keys = HashSet::new();
    for pair in &assets.normal_statistics {
        text(&pair.texture_key, limits, strings)?;
        unique(&mut keys, &pair.texture_key, "法线矩")?;
        let author = authors
            .get(pair.texture_key.as_str())
            .ok_or_else(|| Error::invalid("法线矩", &pair.texture_key, "统计悬空"))?;
        pair.validate_against_author(author)
            .map_err(|e| Error::invalid("法线矩", &pair.texture_key, e))?;
    }
    Ok(())
}
