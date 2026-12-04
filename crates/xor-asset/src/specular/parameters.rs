//! IOR=0是规范固定Fresnel1模式，颜色因子允许超过1；不借clamp接受非法作者值。
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};

/// 唯一IOR作者域；None继承和缺省1.5由使用者保留，不改写成另一份权威。
pub fn validate_material_ior(value: f32) -> XorResult<()> {
    if !value.is_finite() || !(value == 0.0 || value >= 1.0) {
        return Err(XorError::message("材质IOR必须有限且为0或至少1"));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SpecularParameters {
    /// 介质高光权重，作用F0和F90；金属支路不受影响。
    #[serde(deserialize_with = "super::author::factor")]
    pub factor: f32,
    /// 线性RGB作者因子；大于1合法，最终反射率在实际BRDF限定。
    #[serde(deserialize_with = "super::author::color")]
    pub color: [f32; 3],
}
impl Default for SpecularParameters {
    fn default() -> Self {
        Self {
            factor: 1.0,
            color: [1.0; 3],
        }
    }
}
impl SpecularParameters {
    pub fn validate(&self) -> XorResult<()> {
        if !self.factor.is_finite()
            || !(0.0..=1.0).contains(&self.factor)
            || self.color.iter().any(|v| !v.is_finite() || *v < 0.0)
        {
            return Err(XorError::message(
                "高光factor须在[0,1]，color须非负有限且可大于1",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SpecularParameterOverrides {
    #[serde(deserialize_with = "super::author::optional_factor")]
    pub factor: Option<f32>,
    #[serde(deserialize_with = "super::author::optional_color")]
    pub color: Option<[f32; 3]>,
}
impl SpecularParameterOverrides {
    /// None继承，Some(default)显式重置；整体验证后一次发布。
    pub fn validate(&self) -> XorResult<()> {
        self.apply_to(&mut SpecularParameters::default())
    }
    pub fn apply_to(&self, target: &mut SpecularParameters) -> XorResult<()> {
        let next = SpecularParameters {
            factor: self.factor.unwrap_or(target.factor),
            color: self.color.unwrap_or(target.color),
        };
        next.validate()?;
        *target = next;
        Ok(())
    }
}
