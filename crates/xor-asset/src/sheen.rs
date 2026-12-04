//! 后端无关sheen作者参数与纹理槽；None继承、显式默认重置。
mod author;
mod coordinates;
mod parameters;
mod samplers;
mod textures;
pub use coordinates::SheenTextureCoordinates;
pub use parameters::{SheenParameterOverrides, SheenParameters};
pub use samplers::SheenTextureSamplers;
pub use textures::MaterialSheenTextures;
