//! 材质缓存装配；绑定依赖、批次准备和纹理准入各有明确职责。

mod binding_key;
mod bindings;
mod cache;
mod coating;
mod glass;
pub(in crate::canvas_wgpu) mod lightmap;
pub(in crate::canvas_wgpu::scene) mod named;
mod parameters;
mod planning;
#[cfg(feature = "gpu-diagnostics")]
mod probe_binding;
mod quality;
mod specular;
mod surface_layers;
mod terrain_atlas;
mod terrain_control;
pub(in crate::canvas_wgpu::scene) mod terrain_normals;
pub(in crate::canvas_wgpu) use quality::TextureQualityView;
mod preparation;
mod sampling;
mod stats;
mod streaming;
#[cfg(test)]
mod test_access;
pub(super) use binding_key::MaterialBindingKey;
pub(super) use parameters::MaterialParameters;
pub(super) use planning::budget_error;
pub(in crate::canvas_wgpu) use planning::MaterialBindingPlan;
pub(in crate::canvas_wgpu) use preparation::MaterialBatchPreparation;

use std::collections::HashMap;

use super::textures::TextureCache;
use crate::canvas_wgpu::resource_budget::ResourceLease;
use bindings::GpuMaterial;

pub(super) struct MaterialGpuCache {
    textures: TextureCache,
    named: Option<std::sync::Arc<named::BankOwner>>,
    materials: HashMap<MaterialBindingKey, GpuMaterial>,
    parameters: Option<ParameterOwner>,
    sampling: HashMap<sampling::SamplingKey, std::sync::Weak<sampling::SamplingOwner>>,
    sampling_capacity: u64,
    terrain_matrix_capacity: u64,
    terrain_texture_capacity: u64,
    terrain_texture_count: u32,
    control_texture_graph: std::sync::Arc<[crate::production::MaterialGraphTexture]>,
    control_physical_graph: super::textures::TexturePhysicalGraphPlan,
    control_capacity: u64,
    control_count: u32,
    control_graph: std::sync::Arc<[super::terrain::control::ControlGraphEntry]>,
    coating_pending: bool,
    specular_pending: bool,
    glass_pending: bool,
    layers_pending: bool,
    lightmap_pending: bool,
    layers: HashMap<
        surface_layers::LayerSamplingKey,
        std::sync::Weak<surface_layers::LayerSamplingOwner>,
    >,
    layers_graph: std::sync::Arc<[crate::production::MaterialGraphSurfaceSampling]>,
    layers_layout: std::sync::Arc<[[u32; 44]]>,
    glass: HashMap<glass::GlassSamplingKey, std::sync::Weak<glass::GlassSamplingOwner>>,
    glass_layout: std::sync::Arc<[[u32; 32]]>,
    glass_graph: std::sync::Arc<[crate::production::GlassGraphBuffer]>,
    specular: HashMap<specular::SpecSamplingKey, std::sync::Weak<specular::SpecSamplingOwner>>,
    specular_layout: std::sync::Arc<[[u32; 32]]>,
    coating: HashMap<coating::CoatSamplingKey, std::sync::Weak<coating::CoatSamplingOwner>>,
    coating_layout: std::sync::Arc<[[u32; 44]]>,
    sampling_layout: std::sync::Arc<[[u32; 72]]>,
}

/// 原始缓冲句柄与同一次分配的凭证一起克隆，缓存不能提前归还容量。
struct ParameterOwner {
    buffer: wgpu::Buffer,
    lease: ResourceLease,
}

#[cfg(test)]
mod sampling_reference;
#[cfg(test)]
mod sampling_view_reference;

impl MaterialGpuCache {
    pub(super) fn moon_textures<'a>(
        &'a self,
        keys: &crate::canvas_scene::CanvasMoonTextures,
    ) -> [super::textures::TextureBinding<'a>; 2] {
        use super::textures::TextureFallback;
        [
            self.textures
                .binding(Some(&keys.color), TextureFallback::WhiteSrgb),
            self.textures
                .binding(Some(&keys.phase_normal), TextureFallback::WhiteLinear),
        ]
    }
}
