//! 规范默认薄层参数；继承后的未来值必须整体验证后才发布。
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClearcoatParameters {
    pub factor: f32,
    pub roughness: f32,
    /// 同 glTF XY 缩放；任意有限 signed，零值仍保留源 Z 的方向。
    pub normal_scale: f32,
}
impl Default for ClearcoatParameters {
    fn default() -> Self {
        Self {
            factor: 0.0,
            roughness: 0.0,
            normal_scale: 1.0,
        }
    }
}
impl ClearcoatParameters {
    /// 严格校验作者范围，不以截断替代失败。
    pub fn validate(&self) -> XorResult<()> {
        if ![self.factor, self.roughness]
            .into_iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(&v))
            || !self.normal_scale.is_finite()
        {
            return Err(XorError::message(
                "涂层factor/roughness须在[0,1]，normal_scale须有限",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClearcoatParameterOverrides {
    pub factor: Option<f32>,
    pub roughness: Option<f32>,
    pub normal_scale: Option<f32>,
}
impl ClearcoatParameterOverrides {
    /// None 表示继承，Some(0) 明确停用；保留所有有限 signed 法线缩放。
    pub fn validate(&self) -> XorResult<()> {
        self.apply_to(&mut ClearcoatParameters::default())
    }
    /// 未来 resolved 值先验证，失败不污染原有层。
    pub fn apply_to(&self, target: &mut ClearcoatParameters) -> XorResult<()> {
        let next = ClearcoatParameters {
            factor: self.factor.unwrap_or(target.factor),
            roughness: self.roughness.unwrap_or(target.roughness),
            normal_scale: self.normal_scale.unwrap_or(target.normal_scale),
        };
        next.validate()?;
        *target = next;
        Ok(())
    }
}
