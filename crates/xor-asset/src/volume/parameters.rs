//! 作者厚度为mesh单位，吸收距离为world单位；非零厚度不代表拓扑已验证。
use super::VolumeAttenuationDistance;
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VolumeParameters {
    #[serde(deserialize_with = "super::author::nonnegative")]
    pub thickness: f32,
    pub attenuation_distance: VolumeAttenuationDistance,
    #[serde(deserialize_with = "super::author::color")]
    pub attenuation_color: [f32; 3],
}
impl Default for VolumeParameters {
    fn default() -> Self {
        Self {
            thickness: 0.0,
            attenuation_distance: VolumeAttenuationDistance::Infinite,
            attenuation_color: [1.0; 3],
        }
    }
}
impl VolumeParameters {
    pub fn validate(&self) -> XorResult<()> {
        self.attenuation_distance.validate()?;
        if !self.thickness.is_finite()
            || self.thickness < 0.0
            || self
                .attenuation_color
                .iter()
                .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
        {
            return Err(XorError::message("厚度须非负有限，吸收颜色须有限[0,1]"));
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VolumeParameterOverrides {
    #[serde(deserialize_with = "super::author::optional_nonnegative")]
    pub thickness: Option<f32>,
    pub attenuation_distance: Option<VolumeAttenuationDistance>,
    #[serde(deserialize_with = "super::author::optional_color")]
    pub attenuation_color: Option<[f32; 3]>,
}
impl VolumeParameterOverrides {
    pub fn validate(&self) -> XorResult<()> {
        self.apply_to(&mut VolumeParameters::default())
    }
    /// None继承；Some(Infinite)明确恢复无限吸收距离，不以null充当reset。
    pub fn apply_to(&self, target: &mut VolumeParameters) -> XorResult<()> {
        let next = VolumeParameters {
            thickness: self.thickness.unwrap_or(target.thickness),
            attenuation_distance: self
                .attenuation_distance
                .unwrap_or(target.attenuation_distance),
            attenuation_color: self.attenuation_color.unwrap_or(target.attenuation_color),
        };
        next.validate()?;
        *target = next;
        Ok(())
    }
}
