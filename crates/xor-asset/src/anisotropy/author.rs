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
pub(super) fn rotation<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    checked::<D>(f64::deserialize(d)?, true)
}
pub(super) fn optional_rotation<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f32>, D::Error> {
    Option::<f64>::deserialize(d)?
        .map(|v| checked::<D>(v, true))
        .transpose()
}
fn checked<'de, D: Deserializer<'de>>(v: f64, in_range: bool) -> Result<f32, D::Error> {
    if !in_range || !v.is_finite() || v.abs() > f64::from(f32::MAX) {
        return Err(serde::de::Error::custom("材质作者数值超规范或f32有限域"));
    }
    Ok(v as f32)
}
