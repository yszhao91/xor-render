//! 纹理修订缓存装配；CPU计划、资源创建和encoder上传各有明确所有者。
mod allocation;
mod metadata;
pub(in crate::canvas_wgpu) use lightmaps::LightmapGpuPlan;
pub(in crate::canvas_wgpu) use metadata::TextureSamplingMetadata;
mod cache;
mod device_profile;
mod directory;
mod fallback;
pub(in crate::canvas_wgpu) mod lightmaps;
mod normal_moments;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use normal_moments::normal_moment_test_assets;
mod plan;
pub(in crate::canvas_wgpu::scene) use plan::MipUploadPlan;
#[cfg(test)]
mod plan_tests;
mod policy;
mod residency;
mod resident;
mod samplers;
pub(in crate::canvas_wgpu::scene) mod streaming;
pub(in crate::canvas_wgpu::scene) mod terrain_atlas;
use crate::canvas_wgpu::resource_budget::ResourceLease;
pub(in crate::canvas_wgpu) use cache::graph::TexturePhysicalGraphPlan;
pub(in crate::canvas_wgpu) use cache::{TexturePlanMode, TextureUpdatePlan};
pub(in crate::canvas_wgpu) use device_profile::TextureDeviceProfile;
pub(in crate::canvas_wgpu) use directory::TextureResidencyDescriptor;
pub(in crate::canvas_wgpu) use policy::TexturePolicies;
pub(in crate::canvas_wgpu) use resident::ResidentTextureStats;
use std::collections::HashMap;
use std::sync::Arc;
pub(in crate::canvas_wgpu) use streaming::{
    TextureStreamingGraphWrite, TextureStreamingPlan, TextureStreamingStats,
};

#[derive(Clone, Copy)]
pub(super) enum TextureFallback {
    WhiteSrgb,
    WhiteLinear,
    FlatNormal,
}

#[derive(Clone)]
pub(super) struct GpuTexture {
    texture: wgpu::Texture,
    pub(super) view: wgpu::TextureView,
    revision: cache::Revision,
    // 每次实际分配只有一个收费身份；绑定和命令只能克隆该凭证。
    lease: ResourceLease,
    // 只有固定质量经过完整冷内容证明的owner可分享；Auto与fallback不建立此身份。
    physical: Option<cache::physical::ColdPhysicalIdentity>,
}

/// 同一次槽解析确定View与收费身份，避免missing/fallback路径错配。
pub(super) struct TextureBinding<'a> {
    pub(super) view: &'a wgpu::TextureView,
    pub(super) lease: &'a ResourceLease,
    /// 实际尾层恢复作者隐式LOD的每轴导数尺度；missing/fallback始终为1。
    pub(super) sampling_scale: [f32; 2],
    pub(super) source_mips: [u32; 4],
}

pub(super) struct TextureCache {
    textures: HashMap<String, GpuTexture>,
    streaming: streaming::StreamingState,
    normal_moments: normal_moments::MomentCache,
    pub(in crate::canvas_wgpu::scene) lightmaps: lightmaps::LightmapCache,
    white_srgb: GpuTexture,
    white_linear: GpuTexture,
    flat_normal: GpuTexture,
    missing: GpuTexture,
    #[cfg(test)]
    pub(super) sampler: wgpu::Sampler,
    samplers: samplers::SamplerCache,
    rejected_assets: u32,
    // 只在冷提交重算实际描述统计；稳定帧不为诊断扫描纹理目录。
    stats: ResidentTextureStats,
    residency_directory: Arc<[TextureResidencyDescriptor]>,
    encoding_decisions: Arc<[crate::production::TextureEncodingDecision]>,
    physical_graph: TexturePhysicalGraphPlan,
}
