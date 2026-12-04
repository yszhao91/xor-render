//! 无透射默认与显式factor0分别由外层Option保留。
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TransmissionParameters {
    /// 穿过非镜面反射层的光中透射的比例，有限[0,1]。
    #[serde(deserialize_with = "crate::volume::author::unit")]
    pub factor: f32,
}
impl TransmissionParameters {
    pub fn validate(&self) -> XorResult<()> {
        if !self.factor.is_finite() || !(0.0..=1.0).contains(&self.factor) {
            return Err(XorError::message("透射factor必须有限且在[0,1]"));
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TransmissionParameterOverrides {
    #[serde(deserialize_with = "crate::volume::author::optional_unit")]
    pub factor: Option<f32>,
}
impl TransmissionParameterOverrides {
    pub fn validate(&self) -> XorResult<()> {
        self.apply_to(&mut TransmissionParameters::default())
    }
    /// None继承，Some(0)显式重置；验证候选后一次发布。
    pub fn apply_to(&self, target: &mut TransmissionParameters) -> XorResult<()> {
        let next = TransmissionParameters {
            factor: self.factor.unwrap_or(target.factor),
        };
        next.validate()?;
        *target = next;
        Ok(())
    }
}
