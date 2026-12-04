//! 面积概率覆盖的唯一GPU资格、稳定对象seed及全view共享源装配。
pub(in crate::canvas_wgpu::scene) mod geometry;
mod qualification;
mod seed;
pub(in crate::canvas_wgpu::scene) mod source;
pub(in crate::canvas_wgpu::scene) use qualification::{
    validate_geometry, validate_material, validate_object,
};
pub(in crate::canvas_wgpu::scene) use seed::stable_seed;
#[cfg(test)]
mod tests;
