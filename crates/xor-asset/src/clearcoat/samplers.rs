//! 采样状态是用途字段，不创建新的图像身份。
use crate::TextureSamplerDescriptor;
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClearcoatTextureSamplers {
    pub factor: Option<TextureSamplerDescriptor>,
    pub roughness: Option<TextureSamplerDescriptor>,
    pub normal: Option<TextureSamplerDescriptor>,
}
impl ClearcoatTextureSamplers {
    pub fn slots(self) -> [Option<TextureSamplerDescriptor>; 3] {
        [self.factor, self.roughness, self.normal]
    }
    pub fn from_slots(s: [Option<TextureSamplerDescriptor>; 3]) -> Self {
        Self {
            factor: s[0],
            roughness: s[1],
            normal: s[2],
        }
    }
    pub fn resolved(self) -> [TextureSamplerDescriptor; 3] {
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
