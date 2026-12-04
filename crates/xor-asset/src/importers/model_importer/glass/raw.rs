//! glTF作者f64域先验证再缩窄，精确允许已实现字段和KHR_texture_transform。
use super::*;
use serde::Deserialize;
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct RawTransmission {
    pub transmission_factor: Option<f64>,
    pub transmission_texture: Option<serde_json::Value>,
    extras: Option<serde_json::Value>,
    extensions: Option<serde_json::Value>,
}
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct RawVolume {
    thickness_factor: Option<f64>,
    pub thickness_texture: Option<serde_json::Value>,
    attenuation_distance: Option<f64>,
    attenuation_color: Option<[f64; 3]>,
    extras: Option<serde_json::Value>,
    extensions: Option<serde_json::Value>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct RawInfo {
    index: u32,
    #[serde(default)]
    tex_coord: u32,
    extras: Option<serde_json::Value>,
    extensions: Option<serde_json::Value>,
}
fn object(v: &serde_json::Value, fields: &[&str]) -> XorResult<()> {
    if !v.is_object()
        || fields
            .iter()
            .any(|k| v.get(*k).is_some_and(serde_json::Value::is_null))
        || v.get("extensions")
            .is_some_and(|e| !e.as_object().is_some_and(|o| o.is_empty()))
    {
        return Err(error("玻璃扩展对象/null/嵌套扩展无效"));
    }
    Ok(())
}
fn finite(v: f64, valid: bool) -> XorResult<f32> {
    if !valid || !v.is_finite() || v.abs() > f64::from(f32::MAX) {
        return Err(error("玻璃原数值超规范或f32有限域"));
    }
    Ok(v as f32)
}
pub(super) fn transmission(
    v: &serde_json::Value,
) -> XorResult<(RawTransmission, crate::TransmissionParameters)> {
    object(v, &["transmissionFactor", "transmissionTexture"])?;
    let r: RawTransmission = serde_json::from_value(v.clone()).map_err(source::io_error)?;
    let f = r.transmission_factor.unwrap_or(0.0);
    let p = crate::TransmissionParameters {
        factor: finite(f, (0.0..=1.0).contains(&f))?,
    };
    p.validate()?;
    let _ = (&r.extras, &r.extensions);
    Ok((r, p))
}
pub(super) fn volume(v: &serde_json::Value) -> XorResult<(RawVolume, crate::VolumeParameters)> {
    object(
        v,
        &[
            "thicknessFactor",
            "thicknessTexture",
            "attenuationDistance",
            "attenuationColor",
        ],
    )?;
    let r: RawVolume = serde_json::from_value(v.clone()).map_err(source::io_error)?;
    let t = r.thickness_factor.unwrap_or(0.0);
    let c = r.attenuation_color.unwrap_or([1.0; 3]);
    let distance = match r.attenuation_distance {
        None => crate::VolumeAttenuationDistance::Infinite,
        Some(v) => {
            let f = finite(v, v > 0.0)?;
            if f <= 0.0 {
                return Err(error("有限吸收距离缩窄后必须仍大于0"));
            }
            crate::VolumeAttenuationDistance::Finite(f)
        }
    };
    let p = crate::VolumeParameters {
        thickness: finite(t, t >= 0.0)?,
        attenuation_distance: distance,
        attenuation_color: [
            finite(c[0], (0.0..=1.0).contains(&c[0]))?,
            finite(c[1], (0.0..=1.0).contains(&c[1]))?,
            finite(c[2], (0.0..=1.0).contains(&c[2]))?,
        ],
    };
    p.validate()?;
    let _ = (&r.extras, &r.extensions);
    Ok((r, p))
}
pub(super) fn info(v: &serde_json::Value, count: usize) -> XorResult<(usize, u32)> {
    if !v.is_object()
        || ["index", "texCoord"]
            .iter()
            .any(|k| v.get(*k).is_some_and(serde_json::Value::is_null))
    {
        return Err(error("玻璃textureInfo对象/null无效"));
    }
    let r: RawInfo = serde_json::from_value(v.clone()).map_err(source::io_error)?;
    if r.index as usize >= count {
        return Err(error("玻璃texture索引越界"));
    }
    material_extensions::texture_info::validate(v)?;
    let _ = (&r.extras, &r.extensions);
    Ok((r.index as usize, r.tex_coord))
}
fn error(s: &str) -> XorError {
    XorError::message(s)
}
