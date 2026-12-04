//! glTF介质高光参数和两个纹理槽；作者值不在冷链截断。
pub(crate) mod author;
mod coordinates;
mod parameters;
mod samplers;
mod textures;
pub use coordinates::SpecularTextureCoordinates;
pub use parameters::{validate_material_ior, SpecularParameterOverrides, SpecularParameters};
pub use samplers::SpecularTextureSamplers;
pub use textures::MaterialSpecularTextures;

#[cfg(test)]
mod tests;
