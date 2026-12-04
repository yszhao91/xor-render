//! 单用途作者链与typed目录沿原算法收费；联合阶段不复制这些公式。
use super::plan::{add, error, mul};
use super::*;

/// 原4096B基础预留覆盖主项、至多三角色的小目录与捕获证明。
/// 更多角色的recipe/settings/返回wire目录在整个import_roles阶段同活，逐项收费。
/// metadata字符串在规范排序时仅比较项临时存在；持久manifest另由计数writer
/// 按实际转义后长度进入CookArtifactReadLimits，不把64条文本视为免费。
pub(super) fn extra_role_directory(settings_count: usize) -> XorResult<u64> {
    let extra = settings_count.saturating_sub(4) as u64;
    let per_role = std::mem::size_of::<TextureMipRecipe>()
        + std::mem::size_of::<TextureImportSettings>()
        + std::mem::size_of::<ImportedTextureRole>();
    mul(extra, per_role as u64)
}

pub(super) fn legacy_plan(
    source: [u32; 2],
    settings: &TextureImportSettings,
) -> XorResult<(u64, u64, u64)> {
    let [mut w, mut h] = source;
    let first_resize = settings.max_size != 0 && w.max(h) > settings.max_size;
    if first_resize {
        // 原Legacy resize使用f32尺寸，不能用新面积核的整数比例改变旧wire。
        let scale = settings.max_size as f32 / w.max(h) as f32;
        w = ((w as f32 * scale) as u32).max(1);
        h = ((h as f32 * scale) as u32).max(1);
    }
    let base = [w, h];
    let mut raw = 0;
    let mut bc = 0;
    let mut count = 0;
    loop {
        raw = add(raw, mul(mul(w.into(), h.into())?, 4)?)?;
        if settings.format == TextureFormat::Bc7 {
            bc = add(bc, crate::importers::texture_bc7::byte_len(w, h, true)?)?;
        }
        count += 1;
        if !settings.generate_mipmaps || (w == 1 && h == 1) {
            break;
        }
        w = (w / 2).max(1);
        h = (h / 2).max(1);
    }
    let wire = add(
        add(raw, 13 + count * 16)?,
        if bc == 0 {
            0
        } else {
            add(bc, 100 + count * 16)?
        },
    )?;
    if wire > 1 << 30 {
        return Err(error("Legacy完整wire超过1GiB"));
    }
    let peak = super::legacy_work::peak(source, base, first_resize, settings.generate_mipmaps)?;
    Ok((wire, peak, count))
}

pub(super) fn typed_directory(settings: &TextureImportSettings, count: u64) -> XorResult<u64> {
    let mut total = add(
        std::mem::size_of::<TexturePayload>() as u64,
        mul(
            count,
            std::mem::size_of::<crate::TextureMipPayload>() as u64,
        )?,
    )?;
    if settings.format == TextureFormat::Bc7 {
        total = add(
            total,
            add(
                std::mem::size_of::<crate::CookedBc7Chain>() as u64,
                mul(count, std::mem::size_of::<crate::Bc7Mip>() as u64)?,
            )?,
        )?;
    }
    if settings.normal_statistics == TextureNormalStatistics::MomentsV1 {
        total = add(
            total,
            add(
                std::mem::size_of::<crate::NormalMomentChain>() as u64,
                mul(count, std::mem::size_of::<crate::NormalMomentMip>() as u64)?,
            )?,
        )?;
    }
    Ok(total)
}
