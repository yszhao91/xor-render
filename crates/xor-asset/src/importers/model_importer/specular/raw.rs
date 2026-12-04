//! 原JSON f64先验证规范域再缩窄；null不能变为缺省，未知字段不能伪作支持。
use super::*;
use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct RawSpecular {
    pub specular_factor: Option<f64>,
    pub specular_color_factor: Option<[f64; 3]>,
    pub specular_texture: Option<serde_json::Value>,
    pub specular_color_texture: Option<serde_json::Value>,
    pub extras: Option<serde_json::Value>,
    pub extensions: Option<serde_json::Value>,
}
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub(super) struct RawIor {
    pub ior: Option<f64>,
    pub extras: Option<serde_json::Value>,
    pub extensions: Option<serde_json::Value>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct RawInfo {
    pub index: u32,
    #[serde(default)]
    pub tex_coord: u32,
    pub extras: Option<serde_json::Value>,
    pub extensions: Option<serde_json::Value>,
}

pub(super) fn object(value: &serde_json::Value, fields: &[&str]) -> XorResult<()> {
    if !value.is_object()
        || fields
            .iter()
            .any(|key| value.get(*key).is_some_and(serde_json::Value::is_null))
    {
        return Err(error("IOR/高光对象类型或显式null无效"));
    }
    if value
        .get("extensions")
        .is_some_and(|v| !v.as_object().is_some_and(|o| o.is_empty()))
    {
        return Err(error("IOR/高光含未支持嵌套扩展"));
    }
    Ok(())
}
pub(super) fn parameters(
    value: &serde_json::Value,
) -> XorResult<(RawSpecular, crate::SpecularParameters)> {
    object(
        value,
        &[
            "specularFactor",
            "specularColorFactor",
            "specularTexture",
            "specularColorTexture",
        ],
    )?;
    let r: RawSpecular = serde_json::from_value(value.clone()).map_err(source::io_error)?;
    let f = r.specular_factor.unwrap_or(1.0);
    let c = r.specular_color_factor.unwrap_or([1.0; 3]);
    if !f.is_finite()
        || !(0.0..=1.0).contains(&f)
        || c.iter()
            .any(|v| !v.is_finite() || *v < 0.0 || *v > f64::from(f32::MAX))
    {
        return Err(error("高光原数值超出规范或f32有限表示域"));
    }
    let p = crate::SpecularParameters {
        factor: f as f32,
        color: c.map(|v| v as f32),
    };
    p.validate()?;
    let _ = (&r.extras, &r.extensions);
    Ok((r, p))
}
pub(super) fn info(value: &serde_json::Value, count: usize) -> XorResult<RawInfo> {
    if !value.is_object()
        || ["index", "texCoord"]
            .iter()
            .any(|k| value.get(*k).is_some_and(serde_json::Value::is_null))
    {
        return Err(error("高光textureInfo类型或null无效"));
    }
    let i: RawInfo = serde_json::from_value(value.clone()).map_err(source::io_error)?;
    if i.index as usize >= count {
        return Err(error("高光texture索引越界"));
    }
    // 完整定义检查变换结构/原索引；实际UV0/1能力门留给选中槽，不拒无关UV2定义。
    material_extensions::texture_info::validate(value)?;
    let _ = (&i.extras, &i.extensions);
    Ok(i)
}
pub(super) fn error(message: &str) -> XorError {
    XorError::message(message)
}
