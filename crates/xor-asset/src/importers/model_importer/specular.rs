//! KHR两个扩展共用原捕获JSON/纹理表；不重读或绕开SourceProof。
use super::*;
use crate::{TextureAlphaFilter, TextureMipRecipe as Recipe};
mod raw;
use raw::{error, RawIor};

pub(super) fn ior(material: &serde_json::Value) -> XorResult<Option<f32>> {
    let Some(value) = material
        .get("extensions")
        .and_then(|e| e.get("KHR_materials_ior"))
    else {
        return Ok(None);
    };
    raw::object(value, &["ior"])?;
    let r: RawIor = serde_json::from_value(value.clone()).map_err(source::io_error)?;
    let v = r.ior.unwrap_or(1.5);
    if !v.is_finite() || !(v == 0.0 || v >= 1.0) || v > f64::from(f32::MAX) {
        return Err(error("IOR原数值须0或至少1且可由f32有限表示"));
    }
    let value = v as f32;
    crate::validate_material_ior(value)?;
    let _ = (&r.extras, &r.extensions);
    Ok(Some(value))
}
pub(super) fn parse(
    material: &serde_json::Value,
    textures: &[gltf::Texture<'_>],
) -> XorResult<Option<ModelSpecularData>> {
    let Some(value) = material
        .get("extensions")
        .and_then(|e| e.get("KHR_materials_specular"))
    else {
        return Ok(None);
    };
    let (r, parameters) = raw::parameters(value)?;
    let reference = |value: &serde_json::Value, recipe| {
        let i = raw::info(value, textures.len())?;
        material::reference(
            textures[i.index as usize].clone(),
            i.tex_coord,
            recipe,
            value,
        )
    };
    let factor_texture = r
        .specular_texture
        .as_ref()
        .map(|v| reference(v, Recipe::LinearData))
        .transpose()?;
    let color_texture = r
        .specular_color_texture
        .as_ref()
        .map(|v| {
            reference(
                v,
                Recipe::Color {
                    alpha: TextureAlphaFilter::Independent,
                },
            )
        })
        .transpose()?;
    let result = ModelSpecularData {
        parameters,
        factor_texture,
        color_texture,
    };
    result.validate()?;
    Ok(Some(result))
}
pub(super) fn validate_definition(
    material: &serde_json::Value,
    texture_count: usize,
) -> XorResult<()> {
    ior(material)?;
    if let Some(value) = material
        .get("extensions")
        .and_then(|e| e.get("KHR_materials_specular"))
    {
        let (r, _) = raw::parameters(value)?;
        for value in [&r.specular_texture, &r.specular_color_texture]
            .into_iter()
            .flatten()
        {
            raw::info(value, texture_count)?;
        }
    }
    Ok(())
}
