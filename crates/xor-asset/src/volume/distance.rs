//! 有限正世界距离或明确无限；不将Infinity浮点写入冷包。
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use xor_base::{XorError, XorResult};
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum VolumeAttenuationDistance {
    #[default]
    Infinite,
    Finite(f32),
}
impl VolumeAttenuationDistance {
    pub fn validate(self) -> XorResult<()> {
        if matches!(self,Self::Finite(value) if !value.is_finite() || value<=0.0) {
            return Err(XorError::message("有限吸收距离必须为正有限数"));
        }
        Ok(())
    }
}
impl Serialize for VolumeAttenuationDistance {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.validate().map_err(serde::ser::Error::custom)?;
        match self {
            Self::Infinite => serializer.serialize_str("infinite"),
            Self::Finite(value) => serializer.serialize_f32(*value),
        }
    }
}
impl<'de> Deserialize<'de> for VolumeAttenuationDistance {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Text(String),
            Number(f64),
        }
        match Raw::deserialize(deserializer)? {
            Raw::Text(value) if value == "infinite" => Ok(Self::Infinite),
            Raw::Number(value) if value.is_finite() && value > 0.0 => {
                let result = Self::Finite(value as f32);
                result.validate().map_err(serde::de::Error::custom)?;
                Ok(result)
            }
            _ => Err(serde::de::Error::custom(
                "吸收距离只允许infinite或正有限number",
            )),
        }
    }
}
