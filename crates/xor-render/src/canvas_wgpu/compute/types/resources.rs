//! 首片资源是显式ABI texel数据，不等同持久纹理资产支持。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComputeTextureDimension {
    D2,
    D3,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComputeTextureFormat {
    R8Unorm,
    Rgba8Unorm,
    Rgba8UnormSrgb,
    Rgba8Uint,
    Rgba8Sint,
    R32Uint,
    R32Sint,
    R32Float,
    Rgba32Float,
    Rgba32Uint,
    Rgba32Sint,
    Rgba16Float,
}
#[derive(Debug, Clone)]
pub struct ComputeTextureInput {
    pub slot: u32,
    pub dimension: ComputeTextureDimension,
    pub format: ComputeTextureFormat,
    pub extent: [u32; 3],
    pub mips: Vec<Vec<u8>>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComputeTextureViewDimension {
    D2,
    D2Array,
    D3,
    Cube,
    CubeArray,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComputeTextureView {
    pub dimension: ComputeTextureViewDimension,
    pub base_mip: u32,
    pub mip_count: u32,
    pub base_layer: u32,
    pub layer_count: u32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComputeAddressMode {
    ClampToEdge,
    Repeat,
    MirrorRepeat,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComputeFilterMode {
    Nearest,
    Linear,
}
#[derive(Debug, Clone)]
pub struct ComputeSamplerInput {
    pub slot: u32,
    pub address_u: ComputeAddressMode,
    pub address_v: ComputeAddressMode,
    pub address_w: ComputeAddressMode,
    pub mag_filter: ComputeFilterMode,
    pub min_filter: ComputeFilterMode,
    pub mipmap_filter: ComputeFilterMode,
    pub lod_min: f32,
    pub lod_max: f32,
    pub anisotropy: u16,
}
#[derive(Debug, Clone, Copy)]
pub enum ComputeBindingResource {
    Buffer {
        buffer_slot: u32,
        offset: u64,
        size: u64,
    },
    Texture {
        texture_slot: u32,
        view: ComputeTextureView,
    },
    Sampler {
        sampler_slot: u32,
    },
}
#[derive(Debug, Clone, Copy)]
pub struct ComputeTextureReadRange {
    pub texture_slot: u32,
    pub mip: u32,
    pub origin: [u32; 3],
    pub extent: [u32; 3],
}
