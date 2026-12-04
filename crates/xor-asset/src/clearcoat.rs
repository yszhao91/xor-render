//! 涂层三参数与三槽单权威；旧五槽集合不改变 ordinal 或默认序列化。
mod coordinates;
mod parameters;
mod samplers;
mod textures;
pub use coordinates::ClearcoatTextureCoordinates;
pub use parameters::{ClearcoatParameterOverrides, ClearcoatParameters};
pub use samplers::ClearcoatTextureSamplers;
pub use textures::MaterialClearcoatTextures;

#[cfg(test)]
mod tests;
