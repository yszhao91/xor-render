//! 一次冷构建实际全作者链；工作值和序列化字节分离。
use super::{area, color, coverage::Coverage, normal, plan::FilterPlan};
use crate::importers::{
    texture_importer::TextureImportSettings,
    texture_mip::{TextureMipProvenance, TextureMipRecipe as Recipe, TextureNormalY},
    texture_payload::TexturePayload,
};
use xor_base::{XorError, XorResult};
pub(in crate::importers) fn build(
    mut bytes: Vec<u8>,
    plan: FilterPlan,
    settings: &TextureImportSettings,
) -> XorResult<TexturePayload> {
    if bytes.len() as u64 != plan.decoded_rgba_bytes {
        return Err(XorError::message("实际RGBA解码容量与准入计划不符"));
    }
    let recipe = settings.mip_recipe;
    let coverage = Coverage::from_source(&bytes, recipe)?;
    if let Recipe::TangentNormal {
        source_y: TextureNormalY::Negative,
    } = recipe
    {
        // 字节域只翻一次，之后共用+Y decoder，避免另一次float符号路径造成参考差异。
        for pixel in bytes.as_chunks_mut::<4>().0 {
            pixel[1] = 255 - pixel[1];
        }
    }
    let statistics = if settings.normal_statistics == crate::TextureNormalStatistics::MomentsV1 {
        let Recipe::TangentNormal { source_y } = recipe else {
            return Err(XorError::message("法线矩必须借实际作者法线配方"));
        };
        Some(super::super::normal_moments::build(
            &bytes,
            plan.source,
            &plan.extents,
            source_y,
        )?)
    } else {
        None
    };
    let base_extent = plan.extents[0];
    let mut work = area::filter(plan.source, base_extent, recipe, |x, y| {
        let index = (u64::from(y) * u64::from(plan.source[0]) + u64::from(x)) as usize * 4;
        decode(
            bytes[index..index + 4].try_into().expect("已预检RGBA长度"),
            recipe,
            settings.srgb,
        )
    })?;
    let mut output = Vec::with_capacity(plan.extents.len());
    // 无resize保留base字节；Weighted仅修生成层，不承诺修复mip0透明RGB边缘。
    output.push(
        if plan.source == base_extent && !super::mask_area::is_probability(recipe) {
            bytes
        } else {
            encode(&work, recipe, settings.srgb, coverage.as_ref())?
        },
    );
    let mut current = base_extent;
    for &extent in &plan.extents[1..] {
        let next = area::filter(current, extent, recipe, |x, y| {
            Ok(work[(u64::from(y) * u64::from(current[0]) + u64::from(x)) as usize])
        })?;
        output.push(encode(&next, recipe, settings.srgb, coverage.as_ref())?);
        work = next;
        current = extent;
    }
    drop(work);
    let mut payload = TexturePayload::new(settings.srgb, base_extent[0], base_extent[1], output)?;
    let provenance = TextureMipProvenance::for_recipe(recipe)?;
    payload.mip_provenance = Some(provenance);
    if let Some(statistics) = statistics {
        payload.normal_statistics = Some(std::sync::Arc::new(
            statistics.finish(
                provenance,
                payload
                    .mips
                    .iter()
                    .map(|m| (m.width, m.height, m.rgba8.as_ref())),
            )?,
        ));
    }
    payload.validate()?;
    Ok(payload)
}
fn decode(bytes: [u8; 4], recipe: Recipe, srgb: bool) -> XorResult<[f64; 4]> {
    match recipe {
        Recipe::Color { .. } => Ok(color::decode(bytes, recipe, srgb)),
        Recipe::LinearData => Ok(bytes.map(|value| f64::from(value) / 255.0)),
        Recipe::TangentNormal { .. } => normal::decode(bytes),
        Recipe::LegacyBytes => Err(XorError::message("Legacy不能进入新mip工作链")),
    }
}
fn encode(
    work: &[[f64; 4]],
    recipe: Recipe,
    srgb: bool,
    coverage: Option<&Coverage>,
) -> XorResult<Vec<u8>> {
    let count = work
        .len()
        .checked_mul(4)
        .ok_or_else(|| XorError::message("mip RGBA容量溢出"))?;
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(count)
        .map_err(|e| XorError::message(format!("mip RGBA分配失败: {e}")))?;
    for &pixel in work {
        let value = match recipe {
            Recipe::Color { .. } => color::encode(pixel, recipe, srgb),
            Recipe::LinearData => pixel.map(color::linear_byte),
            Recipe::TangentNormal { .. } => normal::encode(pixel),
            Recipe::LegacyBytes => return Err(XorError::message("Legacy不能进入新mip序列化")),
        };
        bytes.extend_from_slice(&value);
    }
    if let Some(coverage) = coverage {
        coverage.adjust(work, &mut bytes)?;
    }
    Ok(bytes)
}
