//! 所有文本数值先检查f64作者域，再检查f32表示；不在边界舍入后才验证。
use serde::{Deserialize, Deserializer};
pub(crate) fn unit<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    let v = f64::deserialize(d)?;
    checked::<D>(v, (0.0..=1.0).contains(&v))
}
pub(crate) fn optional_unit<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f32>, D::Error> {
    Option::<f64>::deserialize(d)?
        .map(|v| checked::<D>(v, (0.0..=1.0).contains(&v)))
        .transpose()
}
pub(super) fn nonnegative<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    let v = f64::deserialize(d)?;
    checked::<D>(v, v >= 0.0)
}
pub(super) fn optional_nonnegative<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<f32>, D::Error> {
    Option::<f64>::deserialize(d)?
        .map(|v| checked::<D>(v, v >= 0.0))
        .transpose()
}
pub(super) fn color<'de, D: Deserializer<'de>>(d: D) -> Result<[f32; 3], D::Error> {
    color_value::<D>(<[f64; 3]>::deserialize(d)?)
}
pub(super) fn optional_color<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<[f32; 3]>, D::Error> {
    Option::<[f64; 3]>::deserialize(d)?
        .map(color_value::<D>)
        .transpose()
}
fn color_value<'de, D: Deserializer<'de>>(v: [f64; 3]) -> Result<[f32; 3], D::Error> {
    Ok([
        checked::<D>(v[0], (0.0..=1.0).contains(&v[0]))?,
        checked::<D>(v[1], (0.0..=1.0).contains(&v[1]))?,
        checked::<D>(v[2], (0.0..=1.0).contains(&v[2]))?,
    ])
}
fn checked<'de, D: Deserializer<'de>>(v: f64, domain: bool) -> Result<f32, D::Error> {
    if !domain || !v.is_finite() || v.abs() > f64::from(f32::MAX) {
        return Err(serde::de::Error::custom("玻璃作者数值超规范或f32有限域"));
    }
    Ok(v as f32)
}
