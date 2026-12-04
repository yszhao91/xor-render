//! 薄壁透射作者参数；alpha始终保留覆盖语义。
mod coordinates;
mod parameters;
mod samplers;
mod textures;
pub use coordinates::TransmissionTextureCoordinates;
pub use parameters::{TransmissionParameterOverrides, TransmissionParameters};
pub use samplers::TransmissionTextureSamplers;
pub use textures::MaterialTransmissionTextures;
