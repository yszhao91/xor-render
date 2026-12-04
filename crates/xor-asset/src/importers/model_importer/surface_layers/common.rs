//! 原JSON f64和textureInfo完整定义预检；实际UV0/1选择复用原reference。
use super::*;
use serde::Deserialize;
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Info {
    pub index: u32,
    #[serde(default)]
    pub tex_coord: u32,
    extras: Option<serde_json::Value>,
    extensions: Option<serde_json::Value>,
}
pub(super) fn object(value: &serde_json::Value, fields: &[&str]) -> XorResult<()> {
    if !value.is_object()
        || fields
            .iter()
            .any(|k| value.get(*k).is_some_and(serde_json::Value::is_null))
        || value
            .get("extensions")
            .is_some_and(|v| !v.as_object().is_some_and(|e| e.is_empty()))
    {
        return Err(XorError::message("各向异性/Sheen对象、null或嵌套扩展无效"));
    }
    Ok(())
}
pub(super) fn number(v: f64, unit: bool) -> XorResult<f32> {
    if !v.is_finite() || v.abs() > f64::from(f32::MAX) || unit && !(0.0..=1.0).contains(&v) {
        return Err(XorError::message("各向异性/Sheen原数值超规范或f32有限域"));
    }
    Ok(v as f32)
}
pub(super) fn info(value: &serde_json::Value, count: usize) -> XorResult<Info> {
    // textureInfo允许已实现的KHR变换；层对象的嵌套扩展拒绝门不能误用于它。
    if !value.is_object()
        || ["index", "texCoord"]
            .iter()
            .any(|k| value.get(*k).is_some_and(serde_json::Value::is_null))
    {
        return Err(XorError::message("新层textureInfo类型或null无效"));
    }
    let info: Info = serde_json::from_value(value.clone()).map_err(source::io_error)?;
    if info.index as usize >= count {
        return Err(XorError::message("新层texture索引越界"));
    }
    super::super::material_extensions::texture_info::validate(value)?;
    let _ = (&info.extras, &info.extensions);
    Ok(info)
}
pub(super) fn reference(
    v: &serde_json::Value,
    textures: &[gltf::Texture<'_>],
    recipe: crate::TextureMipRecipe,
) -> XorResult<ModelTextureReference> {
    let i = info(v, textures.len())?;
    super::super::material::reference(textures[i.index as usize].clone(), i.tex_coord, recipe, v)
}
