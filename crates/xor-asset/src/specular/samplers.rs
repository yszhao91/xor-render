//! 采样状态不参与图像recipe身份；两个槽仍独立消费。
use crate::TextureSamplerDescriptor;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SpecularTextureSamplers {
    pub factor: Option<TextureSamplerDescriptor>,
    pub color: Option<TextureSamplerDescriptor>,
}
impl SpecularTextureSamplers {
    pub fn slots(self) -> [Option<TextureSamplerDescriptor>; 2] {
        [self.factor, self.color]
    }
    pub fn from_slots(s: [Option<TextureSamplerDescriptor>; 2]) -> Self {
        Self {
            factor: s[0],
            color: s[1],
        }
    }
    pub fn resolved(self) -> [TextureSamplerDescriptor; 2] {
        self.slots().map(Option::unwrap_or_default)
    }
    pub fn is_empty(&self) -> bool {
        self.slots().iter().all(Option::is_none)
    }
    pub fn apply_overrides(&mut self, overrides: &Self) {
        *self = Self::from_slots(std::array::from_fn(|i| {
            overrides.slots()[i].or(self.slots()[i])
        }));
    }
}
