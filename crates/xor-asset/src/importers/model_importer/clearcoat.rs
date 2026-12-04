//! 未裁剪原 JSON 的规范三槽；不依赖 crate 未实现的扩展字段。
use super::*;
use crate::{ClearcoatParameters, TextureMipRecipe as Recipe, TextureNormalY};
use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
struct RawCoat {
    clearcoat_factor: Option<f32>,
    clearcoat_roughness_factor: Option<f32>,
    clearcoat_texture: Option<serde_json::Value>,
    clearcoat_roughness_texture: Option<serde_json::Value>,
    clearcoat_normal_texture: Option<serde_json::Value>,
    extras: Option<serde_json::Value>,
    extensions: Option<serde_json::Value>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct RawInfo {
    index: u32,
    #[serde(default)]
    tex_coord: u32,
    scale: Option<f32>,
    extras: Option<serde_json::Value>,
    extensions: Option<serde_json::Value>,
}

pub(super) fn parse(
    raw: &serde_json::Value,
    textures: &[gltf::Texture<'_>],
) -> XorResult<Option<ModelClearcoatData>> {
    let Some(extensions) = raw.get("extensions") else {
        return Ok(None);
    };
    let extensions = extensions
        .as_object()
        .ok_or_else(|| error("材质extensions须为对象"))?;
    let Some(value) = extensions.get("KHR_materials_clearcoat") else {
        return Ok(None);
    };
    reject_nulls(
        value,
        &[
            "clearcoatFactor",
            "clearcoatRoughnessFactor",
            "clearcoatTexture",
            "clearcoatRoughnessTexture",
            "clearcoatNormalTexture",
        ],
    )?;
    let r: RawCoat = serde_json::from_value(value.clone()).map_err(source::io_error)?;
    if r.extensions
        .as_ref()
        .is_some_and(|v| !v.as_object().is_some_and(|o| o.is_empty()))
    {
        return Err(error("涂层包含未支持的嵌套扩展"));
    }
    let factor_texture = r
        .clearcoat_texture
        .as_ref()
        .map(|v| reference(v, textures, Recipe::LinearData, false))
        .transpose()?;
    let roughness_texture = r
        .clearcoat_roughness_texture
        .as_ref()
        .map(|v| reference(v, textures, Recipe::LinearData, false))
        .transpose()?;
    let normal_texture = r
        .clearcoat_normal_texture
        .as_ref()
        .map(|v| {
            reference(
                v,
                textures,
                Recipe::TangentNormal {
                    source_y: TextureNormalY::Positive,
                },
                true,
            )
        })
        .transpose()?;
    let normal_scale = r
        .clearcoat_normal_texture
        .as_ref()
        .map(|v| info(v, true).map(|i| i.scale.unwrap_or(1.0)))
        .transpose()?
        .unwrap_or(1.0);
    let result = ModelClearcoatData {
        parameters: ClearcoatParameters {
            factor: r.clearcoat_factor.unwrap_or(0.0),
            roughness: r.clearcoat_roughness_factor.unwrap_or(0.0),
            normal_scale,
        },
        factor_texture,
        roughness_texture,
        normal_texture,
    };
    result.validate()?;
    let _ = r.extras;
    Ok(Some(result))
}
/// 完整核心验证后补规范扩展的全部定义；能力UV门仍只作用实际使用槽。
pub(super) fn validate_definitions(
    json: &serde_json::Value,
    texture_count: usize,
) -> XorResult<()> {
    for material in json["materials"].as_array().into_iter().flatten() {
        let Some(value) = material
            .get("extensions")
            .and_then(|e| e.get("KHR_materials_clearcoat"))
        else {
            continue;
        };
        reject_nulls(
            value,
            &[
                "clearcoatFactor",
                "clearcoatRoughnessFactor",
                "clearcoatTexture",
                "clearcoatRoughnessTexture",
                "clearcoatNormalTexture",
            ],
        )?;
        let r: RawCoat = serde_json::from_value(value.clone()).map_err(source::io_error)?;
        ClearcoatParameters {
            factor: r.clearcoat_factor.unwrap_or(0.0),
            roughness: r.clearcoat_roughness_factor.unwrap_or(0.0),
            normal_scale: 1.0,
        }
        .validate()?;
        for (texture, normal) in [
            (&r.clearcoat_texture, false),
            (&r.clearcoat_roughness_texture, false),
            (&r.clearcoat_normal_texture, true),
        ] {
            if let Some(texture) = texture {
                if info(texture, normal)?.index as usize >= texture_count {
                    return Err(error("涂层texture索引越界"));
                }
            }
        }
    }
    Ok(())
}
fn reference(
    value: &serde_json::Value,
    textures: &[gltf::Texture<'_>],
    recipe: Recipe,
    normal: bool,
) -> XorResult<ModelTextureReference> {
    let i = info(value, normal)?;
    let texture = textures
        .get(i.index as usize)
        .ok_or_else(|| error("涂层texture索引越界"))?;
    material::reference(texture.clone(), i.tex_coord, recipe, value)
}
fn info(value: &serde_json::Value, normal: bool) -> XorResult<RawInfo> {
    reject_nulls(value, &["index", "texCoord", "scale"])?;
    if !normal && value.get("scale").is_some() {
        return Err(error("仅normalTexture允许scale"));
    }
    let i: RawInfo = serde_json::from_value(value.clone()).map_err(source::io_error)?;
    if i.scale.is_some_and(|v| !v.is_finite()) {
        return Err(error("涂层normal scale必须有限"));
    }
    // 逐槽扩展由 coordinates::parse 同源严格检查；extras不影响实际渲染。
    let _ = (&i.extras, &i.extensions);
    Ok(i)
}
fn reject_nulls(v: &serde_json::Value, keys: &[&str]) -> XorResult<()> {
    if !v.is_object()
        || keys
            .iter()
            .any(|key| v.get(*key).is_some_and(serde_json::Value::is_null))
    {
        return Err(error("涂层/textureInfo类型或显式null无效"));
    }
    Ok(())
}
fn error(message: &str) -> XorError {
    XorError::message(message)
}
