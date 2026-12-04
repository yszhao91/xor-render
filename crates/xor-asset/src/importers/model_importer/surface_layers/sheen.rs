//! 规范sheen由原同捕获JSON解析；通道和独立UV/sampler不换语义。
use super::*;
use serde::Deserialize;
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
struct Raw {
    pub sheen_color_factor: Option<[f64; 3]>,
    pub sheen_roughness_factor: Option<f64>,
    pub sheen_color_texture: Option<serde_json::Value>,
    pub sheen_roughness_texture: Option<serde_json::Value>,
    extras: Option<serde_json::Value>,
    extensions: Option<serde_json::Value>,
}
fn parameters(v: &serde_json::Value) -> XorResult<(Raw, crate::SheenParameters)> {
    common::object(
        v,
        &[
            "sheenColorFactor",
            "sheenRoughnessFactor",
            "sheenColorTexture",
            "sheenRoughnessTexture",
        ],
    )?;
    let r: Raw = serde_json::from_value(v.clone()).map_err(source::io_error)?;
    let color = r.sheen_color_factor.unwrap_or([0.0; 3]);
    let p = crate::SheenParameters {
        color: [
            common::number(color[0], true)?,
            common::number(color[1], true)?,
            common::number(color[2], true)?,
        ],
        roughness: common::number(r.sheen_roughness_factor.unwrap_or(0.0), true)?,
    };
    p.validate()?;
    let _ = (&r.extras, &r.extensions);
    Ok((r, p))
}
pub(in crate::importers::model_importer) fn parse(
    m: &serde_json::Value,
    textures: &[gltf::Texture<'_>],
) -> XorResult<Option<ModelSheenData>> {
    let Some(v) = m
        .get("extensions")
        .and_then(|e| e.get("KHR_materials_sheen"))
    else {
        return Ok(None);
    };
    let (r, parameters) = parameters(v)?;
    let color_texture = r
        .sheen_color_texture
        .as_ref()
        .map(|v| {
            common::reference(
                v,
                textures,
                crate::TextureMipRecipe::Color {
                    alpha: crate::TextureAlphaFilter::Independent,
                },
            )
        })
        .transpose()?;
    let roughness_texture = r
        .sheen_roughness_texture
        .as_ref()
        .map(|v| common::reference(v, textures, crate::TextureMipRecipe::LinearData))
        .transpose()?;
    let result = ModelSheenData {
        parameters,
        color_texture,
        roughness_texture,
    };
    result.validate()?;
    Ok(Some(result))
}
pub(super) fn validate_definition(m: &serde_json::Value, count: usize) -> XorResult<()> {
    if let Some(v) = m
        .get("extensions")
        .and_then(|e| e.get("KHR_materials_sheen"))
    {
        let (r, _) = parameters(v)?;
        for value in [&r.sheen_color_texture, &r.sheen_roughness_texture]
            .into_iter()
            .flatten()
        {
            common::info(value, count)?;
        }
    }
    Ok(())
}
