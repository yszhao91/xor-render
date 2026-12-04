//! 参数按规范域保真；显式0仍是存在的层，不通过默认数值抹掉声明。
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SheenParameters {
    #[serde(deserialize_with = "super::author::color")]
    pub color: [f32; 3],
    #[serde(deserialize_with = "super::author::unit")]
    pub roughness: f32,
}
impl Default for SheenParameters {
    fn default() -> Self {
        Self {
            color: [0.0; 3],
            roughness: 0.0,
        }
    }
}
impl SheenParameters {
    pub fn validate(&self) -> XorResult<()> {
        if !self.roughness.is_finite()
            || !(0.0..=1.0).contains(&self.roughness)
            || self
                .color
                .iter()
                .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
        {
            return Err(XorError::message("Sheen颜色与roughness须在[0,1]有限域"));
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SheenParameterOverrides {
    #[serde(deserialize_with = "super::author::optional_color")]
    pub color: Option<[f32; 3]>,
    #[serde(deserialize_with = "super::author::optional_unit")]
    pub roughness: Option<f32>,
}
impl SheenParameterOverrides {
    /// None继承、Some(default)重置；验证全部作者数值后一次发布。
    pub fn validate(&self) -> XorResult<()> {
        self.apply_to(&mut SheenParameters::default())
    }
    pub fn apply_to(&self, target: &mut SheenParameters) -> XorResult<()> {
        let next = SheenParameters {
            color: self.color.unwrap_or(target.color),
            roughness: self.roughness.unwrap_or(target.roughness),
        };
        next.validate()?;
        *target = next;
        Ok(())
    }
}
