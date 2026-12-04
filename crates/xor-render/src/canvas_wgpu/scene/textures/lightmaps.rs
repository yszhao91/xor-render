//! 原TextureCache的一份静态HDR目录；原resident预算联合准入，无独立额度。
mod commit;
pub(in crate::canvas_wgpu::scene) mod graph;
mod owner;
mod plan;
pub(in crate::canvas_wgpu::scene) use owner::LightmapCache;
pub(in crate::canvas_wgpu) use plan::LightmapGpuPlan;
