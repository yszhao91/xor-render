//! 生产帧图入口；类型、编译、装配和访问合同分别归属子模块。
mod api;
mod exports;
pub use exports::*;
mod assembly;
mod auxiliary;
mod bounded;
#[cfg(test)]
mod bounded_identity_tests;
#[cfg(test)]
mod bounded_tests;
mod compilation;
mod compute;
mod fullscreen;
pub(crate) use fullscreen::{FullscreenGraphLayout, FullscreenGraphStep};
mod empty;
pub(crate) use compute::{
    ComputeGraphBuffer, ComputeGraphCopy, ComputeGraphLayout, ComputeGraphResource,
    ComputeGraphTexture, ComputeGraphTextureCopy,
};
mod environment;
mod environment_batch;
#[cfg(test)]
mod environment_tests;
mod errors;
mod geometry;
#[cfg(test)]
mod geometry_tests;
mod glass;
mod reflection_probes;
mod sheen;
pub(crate) use reflection_probes::ReflectionProbeGraphLayout;
#[cfg(feature = "wgpu-backend")]
pub(crate) use reflection_probes::{
    ReflectionProbeGraphAccess, ReflectionProbeGraphFormat, ReflectionProbeGraphResource,
};
mod skinning;
pub(crate) use sheen::SheenGraphLayout;
#[cfg(feature = "wgpu-backend")]
pub(crate) use sheen::{
    SheenGraphBuffer, SheenGraphCook, SheenGraphRecipe, SheenGraphRecipeKind, SheenGraphTexture,
};
#[cfg(test)]
mod legacy_occlusion_baseline;
mod light_directory;
mod lightmaps;
pub(crate) use lightmaps::LightmapGraphLayout;
#[cfg(feature = "wgpu-backend")]
pub(crate) use lightmaps::LightmapGraphTexture;
mod hlod;
mod local_shadows;
mod lod;
#[cfg(test)]
mod lod_tests;
mod materials;
mod msaa;
#[cfg(test)]
mod msaa_tests;
mod occlusion;
mod occlusion_query;
#[cfg(any(feature = "wgpu-backend", test))]
#[cfg(test)]
mod occlusion_tests;
mod particles;
mod post;
mod scene_post;
mod spatial_coarse;
mod terrain;
pub(crate) use particles::ParticleGraphLayout;
#[cfg(feature = "wgpu-backend")]
pub(crate) use particles::{ParticleGraphBuffer, ParticleGraphEmitter};
pub(crate) use scene_post::ScenePostGraphLayout;
#[cfg(test)]
mod joint_hlod_probe_tests;
mod resources;
mod scene_inputs;
mod screen_ao;
mod shadow_casters;
mod shadows;
#[cfg(test)]
mod spatial_aa_tests;
#[cfg(test)]
mod tests;
mod texture_streaming;
mod types;
mod wind;
pub(crate) use wind::WindGraphBuffer;

use super::ProductionRendererConfig;

mod draw_count;
mod shadow_csm;

mod temporal;

pub(crate) mod output_capture;
