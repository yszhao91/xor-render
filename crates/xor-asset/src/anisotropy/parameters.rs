//! 参数按规范域保真；显式0仍是存在的层，不通过默认数值抹掉声明。
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AnisotropyParameters {
    #[serde(deserialize_with = "super::author::unit")]
    pub strength: f32,
    #[serde(deserialize_with = "super::author::rotation")]
    pub rotation: f32,
}
impl Default for AnisotropyParameters {
    fn default() -> Self {
        Self {
            strength: 0.0,
            rotation: 0.0,
        }
    }
}
impl AnisotropyParameters {
    pub fn validate(&self) -> XorResult<()> {
        if !self.strength.is_finite()
            || !(0.0..=1.0).contains(&self.strength)
            || !self.rotation.is_finite()
        {
            return Err(XorError::message(
                "各向异性strength须[0,1]，rotation须有限弧度",
            ));
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AnisotropyParameterOverrides {
    #[serde(deserialize_with = "super::author::optional_unit")]
    pub strength: Option<f32>,
    #[serde(deserialize_with = "super::author::optional_rotation")]
    pub rotation: Option<f32>,
}
impl AnisotropyParameterOverrides {
    /// None继承、Some(default)重置；验证全部作者数值后一次发布。
    pub fn validate(&self) -> XorResult<()> {
        self.apply_to(&mut AnisotropyParameters::default())
    }
    pub fn apply_to(&self, target: &mut AnisotropyParameters) -> XorResult<()> {
        let next = AnisotropyParameters {
            strength: self.strength.unwrap_or(target.strength),
            rotation: self.rotation.unwrap_or(target.rotation),
        };
        next.validate()?;
        *target = next;
        Ok(())
    }
}
