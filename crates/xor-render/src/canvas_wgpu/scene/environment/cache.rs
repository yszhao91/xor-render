//! 有界当前缓存；所有raw绑定依赖和票据保持配对，不全局强句柄注册。
use super::{
    binding::{EnvironmentBufferBinding, EnvironmentTextureBinding},
    binding_cache::{CookBindingCreation, CookBindingReuse},
    dispatch::DiffuseDispatch,
    layout::EnvironmentLayout,
    lifetime::CookCompletionToken,
    pipeline::CookPipelines,
    recipes::{Recipe, RecipePlan},
    types::EnvironmentSourceIdentity,
};
use crate::{canvas_wgpu::resource_budget::ResourceLease, production::EnvironmentParameters};
use std::sync::{Arc, atomic::AtomicU64};

#[derive(Debug)]
pub(super) struct FallbackBank {
    pub black: EnvironmentTextureBinding,
    pub zero_dfg: EnvironmentTextureBinding,
    pub params: EnvironmentBufferBinding,
    pub parameters: EnvironmentParameters,
    pub sampler: wgpu::Sampler,
}

#[derive(Debug)]
pub(super) struct DfgResource {
    pub binding: EnvironmentTextureBinding,
    pub completion: CookCompletionToken,
}

#[derive(Debug)]
pub(super) struct HdrVersion {
    pub binding_reuse: CookBindingReuse,
    pub diffuse_dispatch: DiffuseDispatch,
    pub version_id: u64,
    pub source: EnvironmentSourceIdentity,
    pub layout: EnvironmentLayout,
    // 原始Cube是天空实际FS输入；Cook完成后仍由同版本/同票据持有。
    pub source_cube: EnvironmentTextureBinding,
    pub diffuse: EnvironmentTextureBinding,
    pub prefilter: EnvironmentTextureBinding,
    pub params: EnvironmentBufferBinding,
    pub dfg: Arc<DfgResource>,
    pub sampler: wgpu::Sampler,
    pub completion: CookCompletionToken,
    pub encoded_cooks: AtomicU64,
    pub maximum_absolute_quantization_error: f64,
    pub maximum_relative_quantization_error: f64,
}

#[derive(Debug)]
pub(super) struct BoundRecipe {
    pub bind_group: wgpu::BindGroup,
    pub recipe: Recipe,
    pub parameter_offset: u32,
}

#[derive(Debug)]
pub(super) struct CookScratch {
    // 先drop raw BG，再退纹理/Buffer元数据票据；宿主命令仍有自己的读者。
    pub bound_recipes: Vec<BoundRecipe>,
    pub binding_creation: CookBindingCreation,
    pub pipelines: Arc<CookPipelines>,
    pub panorama: EnvironmentTextureBinding,
    pub source_cube: EnvironmentTextureBinding,
    pub projection_radiance: EnvironmentTextureBinding,
    pub projection_directions: EnvironmentTextureBinding,
    pub slab: EnvironmentBufferBinding,
    pub plan: RecipePlan,
    pub output_leases: [ResourceLease; 3],
}

impl CookScratch {
    pub(super) fn logical_bytes(&self) -> u64 {
        self.panorama.lease.bytes()
            + self.projection_radiance.lease.bytes()
            + self.projection_directions.lease.bytes()
            + self.slab.lease.bytes()
    }
}

#[derive(Debug)]
pub(super) struct HdrCurrent {
    pub version: Arc<HdrVersion>,
    pub scratch: Option<Arc<CookScratch>>,
    pub parameters: EnvironmentParameters,
}
