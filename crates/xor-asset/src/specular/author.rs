//! 文本作者f64在缩窄前检查域，防相邻非法值经f32舍入变成合法边界。
use serde::{Deserialize, Deserializer};

pub(crate) fn ior<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<f32>, D::Error> {
    let value = Option::<f64>::deserialize(deserializer)?;
    value
        .map(|v| checked::<D>(v, v == 0.0 || v >= 1.0))
        .transpose()
}
pub(super) fn factor<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f32, D::Error> {
    let value = f64::deserialize(deserializer)?;
    checked::<D>(value, (0.0..=1.0).contains(&value))
}
pub(super) fn optional_factor<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<f32>, D::Error> {
    Option::<f64>::deserialize(deserializer)?
        .map(|v| checked::<D>(v, (0.0..=1.0).contains(&v)))
        .transpose()
}
pub(super) fn color<'de, D: Deserializer<'de>>(deserializer: D) -> Result<[f32; 3], D::Error> {
    color_value::<D>(<[f64; 3]>::deserialize(deserializer)?)
}
pub(super) fn optional_color<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<[f32; 3]>, D::Error> {
    Option::<[f64; 3]>::deserialize(deserializer)?
        .map(color_value::<D>)
        .transpose()
}
fn color_value<'de, D: Deserializer<'de>>(v: [f64; 3]) -> Result<[f32; 3], D::Error> {
    Ok([
        checked::<D>(v[0], v[0] >= 0.0)?,
        checked::<D>(v[1], v[1] >= 0.0)?,
        checked::<D>(v[2], v[2] >= 0.0)?,
    ])
}
fn checked<'de, D: Deserializer<'de>>(v: f64, in_range: bool) -> Result<f32, D::Error> {
    if !in_range || !v.is_finite() || v.abs() > f64::from(f32::MAX) {
        return Err(serde::de::Error::custom(
            "IOR/高光作者数值超规范或f32有限域",
        ));
    }
    Ok(v as f32)
}
