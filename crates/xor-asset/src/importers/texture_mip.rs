//! 纹理 mip 配方的唯一类型、规范化身份及已完成作者链来源。
mod alpha;
mod metadata;
mod types;
mod validation;
pub use types::{
    TextureAlphaFilter, TextureMipBuildLimits, TextureMipProvenance, TextureMipRecipe,
    TextureNormalY,
};
