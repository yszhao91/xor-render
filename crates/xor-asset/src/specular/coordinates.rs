//! 两槽UV沿唯一变换类型；None继承，Some(default)明确重置。
use crate::TextureUvTransform;
use serde::{Deserialize, Serialize};
use xor_base::XorResult;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SpecularTextureCoordinates {
    pub factor: Option<TextureUvTransform>,
    pub color: Option<TextureUvTransform>,
}
impl SpecularTextureCoordinates {
    pub fn slots(self) -> [Option<TextureUvTransform>; 2] {
        [self.factor, self.color]
    }
    pub fn from_slots(s: [Option<TextureUvTransform>; 2]) -> Self {
        Self {
            factor: s[0],
            color: s[1],
        }
    }
    pub fn resolved(self) -> [TextureUvTransform; 2] {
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
