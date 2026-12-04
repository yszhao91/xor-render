//! 在原textureInfo上解析KHR覆盖，不能由未启用的gltf feature静默丢掉。
use super::*;
use crate::TextureUvTransform;
use serde::Deserialize;
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Extension {
    offset: Option<[f32; 2]>,
    rotation: Option<f32>,
    scale: Option<[f32; 2]>,
    #[serde(rename = "texCoord")]
    tex_coord: Option<u32>,
    // glTF通用extras不改变纹理语义。
    extras: Option<serde_json::Value>,
    extensions: Option<serde_json::Value>,
}
pub(super) fn parse(coord: u32, raw: &serde_json::Value) -> XorResult<TextureUvTransform> {
    let mut result = TextureUvTransform {
        tex_coord: coord,
        ..Default::default()
    };
    if let Some(extensions) = raw.get("extensions") {
        let object = extensions
            .as_object()
            .ok_or_else(|| XorError::message("textureInfo扩展必须为对象"))?;
        for (name, value) in object {
            if name != "KHR_texture_transform" {
                return Err(XorError::message("实际textureInfo含未支持的扩展"));
            }
            if value
                .get("extensions")
                .is_some_and(|v| !v.as_object().is_some_and(|o| o.is_empty()))
            {
                return Err(XorError::message("KHR纹理变换含未支持的嵌套扩展"));
            }
            if ["offset", "rotation", "scale", "texCoord"]
                .iter()
                .any(|key| value.get(*key).is_some_and(serde_json::Value::is_null))
            {
                return Err(XorError::message("KHR纹理变换显式null不符合作者schema"));
            }
            let e: Extension = serde_json::from_value(value.clone()).map_err(source::io_error)?;
            if e.extensions
                .as_ref()
                .is_some_and(|v| !v.as_object().is_some_and(|o| o.is_empty()))
            {
                return Err(XorError::message("KHR纹理变换含未支持的嵌套扩展"));
            }
            result.tex_coord = e.tex_coord.unwrap_or(coord);
            result.offset = e.offset.unwrap_or([0.0; 2]);
            result.rotation = e.rotation.unwrap_or(0.0);
            result.scale = e.scale.unwrap_or([1.0; 2]);
            let _ = e.extras;
        }
    }
    result.validate()?;
    Ok(result)
}
/// 返回实际槽选择；缺省材质无纹理，不要求不存在的UV属性。
pub(super) fn material_uses(
    m: &gltf::Material<'_>,
    raw: &serde_json::Value,
    textures: &[gltf::Texture<'_>],
) -> XorResult<[bool; 2]> {
    let data = material::data(m.clone(), raw, textures)?;
    let mut uses = [false; 2];
    for r in data.texture_references() {
        uses[r.uv_transform.tex_coord as usize] = true;
    }
    Ok(uses)
}
