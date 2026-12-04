//! 体积厚度和世界距离；无限不与继承None或非法浮点混同。
pub(crate) mod author;
mod coordinates;
mod distance;
mod parameters;
mod samplers;
mod textures;
mod transform;
pub use coordinates::VolumeTextureCoordinates;
pub use distance::VolumeAttenuationDistance;
pub use parameters::{VolumeParameterOverrides, VolumeParameters};
pub use samplers::VolumeTextureSamplers;
pub use textures::MaterialVolumeTextures;
pub use transform::ModelVolumeTransform;
