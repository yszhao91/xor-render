//! 三槽坐标与原五槽同型：None 继承，Some(default) 明确重置。
use crate::TextureUvTransform;
use serde::{Deserialize, Serialize};
use xor_base::XorResult;
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClearcoatTextureCoordinates {
    pub factor: Option<TextureUvTransform>,
    pub roughness: Option<TextureUvTransform>,
    pub normal: Option<TextureUvTransform>,
}
impl ClearcoatTextureCoordinates {
    pub fn slots(self) -> [Option<TextureUvTransform>; 3] {
        [self.factor, self.roughness, self.normal]
    }
    pub fn from_slots(s: [Option<TextureUvTransform>; 3]) -> Self {
        Self {
            factor: s[0],
            roughness: s[1],
            normal: s[2],
        }
    }
    pub fn resolved(self) -> [TextureUvTransform; 3] {
        self.slots().map(Option::unwrap_or_default)
    }
    pub fn is_empty(&self) -> bool {
        self.slots().iter().all(Option::is_none)
    }
    pub fn validate(&self) -> XorResult<()> {
        for v in self.slots().into_iter().flatten() {
            v.validate()?;
        }
        Ok(())
    }
    pub fn apply_overrides(&mut self, overrides: &Self) {
        *self = Self::from_slots(std::array::from_fn(|i| {
            overrides.slots()[i].or(self.slots()[i])
        }));
    }
}
