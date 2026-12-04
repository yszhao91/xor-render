//! 独立阴影的实际资源与整批准入；世界bounds/灯矩阵仍由主帧提交后产生。
mod allocation;
#[cfg(test)]
mod csm_tests;
mod directory;
mod layers;
mod planning;
mod state;
#[cfg(test)]
mod tests;
mod types;
mod uniforms;

pub(in crate::canvas_wgpu::scene) use layers::ShadowLayerRef;
pub(in crate::canvas_wgpu) use planning::ShadowFamiliesPlan;
pub(in crate::canvas_wgpu) use state::ShadowFamilyState;
pub(in crate::canvas_wgpu) use types::{ShadowFamilyKey, ShadowFamilyLayout, ShadowFamilyRef};
