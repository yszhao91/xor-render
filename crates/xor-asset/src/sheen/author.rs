//! 作者f64先验证再缩窄；不能把邻近非法数舍入为合法边界。
use serde::{Deserialize, Deserializer};
pub(super) fn unit<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    let v = f64::deserialize(d)?;
    checked::<D>(v, (0.0..=1.0).contains(&v))
}
pub(super) fn optional_unit<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f32>, D::Error> {
    Option::<f64>::deserialize(d)?
        .map(|v| checked::<D>(v, (0.0..=1.0).contains(&v)))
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
fn checked<'de, D: Deserializer<'de>>(v: f64, in_range: bool) -> Result<f32, D::Error> {
    if !in_range || !v.is_finite() || v.abs() > f64::from(f32::MAX) {
        return Err(serde::de::Error::custom("材质作者数值超规范或f32有限域"));
    }
    Ok(v as f32)
}
