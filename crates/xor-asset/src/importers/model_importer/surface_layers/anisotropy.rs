//! 规范anisotropy由原同捕获JSON解析；通道和独立UV/sampler不换语义。
use super::*;
use serde::Deserialize;
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
struct Raw {
    pub anisotropy_strength: Option<f64>,
    pub anisotropy_rotation: Option<f64>,
    pub anisotropy_texture: Option<serde_json::Value>,
    extras: Option<serde_json::Value>,
    extensions: Option<serde_json::Value>,
}
fn parameters(v: &serde_json::Value) -> XorResult<(Raw, crate::AnisotropyParameters)> {
    common::object(
        v,
        &[
            "anisotropyStrength",
            "anisotropyRotation",
            "anisotropyTexture",
        ],
    )?;
    let r: Raw = serde_json::from_value(v.clone()).map_err(source::io_error)?;
    let p = crate::AnisotropyParameters {
        strength: common::number(r.anisotropy_strength.unwrap_or(0.0), true)?,
        rotation: common::number(r.anisotropy_rotation.unwrap_or(0.0), false)?,
    };
    p.validate()?;
    let _ = (&r.extras, &r.extensions);
    Ok((r, p))
}
pub(in crate::importers::model_importer) fn parse(
    m: &serde_json::Value,
    textures: &[gltf::Texture<'_>],
) -> XorResult<Option<ModelAnisotropyData>> {
    let Some(v) = m
        .get("extensions")
        .and_then(|e| e.get("KHR_materials_anisotropy"))
    else {
        return Ok(None);
    };
    let (r, parameters) = parameters(v)?;
    let texture = r
        .anisotropy_texture
        .as_ref()
        .map(|v| common::reference(v, textures, crate::TextureMipRecipe::LinearData))
        .transpose()?;
    let result = ModelAnisotropyData {
        parameters,
        texture,
    };
    result.validate()?;
    Ok(Some(result))
}
pub(super) fn validate_definition(m: &serde_json::Value, count: usize) -> XorResult<()> {
    if let Some(v) = m
        .get("extensions")
        .and_then(|e| e.get("KHR_materials_anisotropy"))
    {
        let (r, _) = parameters(v)?;
        for value in [&r.anisotropy_texture].into_iter().flatten() {
            common::info(value, count)?;
        }
    }
    Ok(())
}
