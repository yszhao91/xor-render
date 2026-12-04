//! 新扩展textureInfo的完整规范定义检查；实际UV集合资格另由选中primitive判定。
use super::*;
use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Transform {
    offset: Option<[f64; 2]>,
    rotation: Option<f64>,
    scale: Option<[f64; 2]>,
    #[serde(rename = "texCoord")]
    tex_coord: Option<u32>,
    extras: Option<serde_json::Value>,
    extensions: Option<serde_json::Value>,
}
pub(in crate::importers::model_importer) fn validate(value: &serde_json::Value) -> XorResult<()> {
    let Some(extensions) = value.get("extensions") else {
        return Ok(());
    };
    let object = extensions
        .as_object()
        .ok_or_else(|| XorError::message("textureInfo extensions须为对象"))?;
    for (name, value) in object {
        if name != "KHR_texture_transform" || !value.is_object() {
            return Err(XorError::message("高光textureInfo扩展未支持或非对象"));
        }
        if ["offset", "rotation", "scale", "texCoord"]
            .iter()
            .any(|k| value.get(*k).is_some_and(serde_json::Value::is_null))
        {
            return Err(XorError::message("高光纹理变换显式null无效"));
        }
        let t: Transform = serde_json::from_value(value.clone()).map_err(source::io_error)?;
        if t.offset
            .into_iter()
            .flatten()
            .chain(t.scale.into_iter().flatten())
            .chain(t.rotation)
            .any(|v| !v.is_finite() || v.abs() > f64::from(f32::MAX))
            || t.extensions
                .as_ref()
                .is_some_and(|v| !v.as_object().is_some_and(|o| o.is_empty()))
        {
            return Err(XorError::message("高光变换数值或嵌套扩展无效"));
        }
        let _ = (&t.extras, t.tex_coord);
    }
    Ok(())
}
