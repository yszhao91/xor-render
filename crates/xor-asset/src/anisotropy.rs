//! 后端无关anisotropy作者参数与纹理槽；None继承、显式默认重置。
mod author;
mod coordinates;
mod parameters;
mod samplers;
mod textures;
pub use coordinates::AnisotropyTextureCoordinates;
pub use parameters::{AnisotropyParameterOverrides, AnisotropyParameters};
pub use samplers::AnisotropyTextureSamplers;
pub use textures::MaterialAnisotropyTextures;
