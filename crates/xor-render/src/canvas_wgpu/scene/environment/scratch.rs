//! 已准入的完整Cook scratch与每recipe真实绑定；源mip视图范围精确。
use super::{
    allocation,
    binding::EnvironmentBufferBinding,
    binding_cache::CookBindingCache,
    cache::{BoundRecipe, CookScratch, HdrVersion},
    layout::EnvironmentLayout,
    pipeline::CookPipelines,
    recipe_bindings::RecipeBindings,
    recipes::RecipePlan,
};
use crate::canvas_wgpu::resource_budget::ResourceLease;
use std::sync::Arc;

pub(super) struct ScratchTickets {
    pub panorama: ResourceLease,
    pub projection_radiance: ResourceLease,
    pub projection_directions: ResourceLease,
    pub slab: ResourceLease,
}

pub(super) fn create(
    device: &wgpu::Device,
    layout: &EnvironmentLayout,
    version: &HdrVersion,
    plan: RecipePlan,
    tickets: ScratchTickets,
    pipelines: Arc<CookPipelines>,
) -> CookScratch {
    debug_assert_eq!(plan.diffuse_dispatch, version.diffuse_dispatch);
    debug_assert_eq!(plan.diffuse_dispatch, pipelines.diffuse_dispatch);
    let panorama = allocation::texture(
        device,
        "Xor HDR source panorama",
        layout.source_extent,
        1,
        1,
        wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        tickets.panorama,
    );
    let source_cube = version.source_cube.clone();
    let projection_radiance = allocation::projection(
        device,
        "Xor source32 radiance solid-angle grid",
        tickets.projection_radiance,
    );
    let projection_directions = allocation::projection(
        device,
        "Xor source32 unit-direction grid",
        tickets.projection_directions,
    );
    assert_eq!(tickets.slab.bytes(), plan.slab.bytes);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Xor immutable environment Cook recipe slab"),
        size: plan.slab.bytes,
        usage: wgpu::BufferUsages::UNIFORM,
        mapped_at_creation: true,
    });
    plan.slab.initialize(&buffer, &plan.recipes);
    let slab = EnvironmentBufferBinding {
        buffer,
        lease: tickets.slab,
    };
    let pano_sampler = allocation::panorama_sampler(device);
    let mut bound_recipes = Vec::with_capacity(plan.recipes.len());
    let bindings = RecipeBindings {
        panorama: &panorama.view,
        source_cube: &source_cube.texture,
        projection_radiance: &projection_radiance.view,
        projection_directions: &projection_directions.view,
        version,
        slab: &slab.buffer,
        pano_sampler: &pano_sampler,
        pipelines: &pipelines,
    };
    let mut binding_cache = CookBindingCache::new(version.binding_reuse);
    for (index, recipe) in plan.recipes.iter().enumerate() {
        bound_recipes.push(BoundRecipe {
            bind_group: binding_cache.bind(device, &bindings, recipe),
            recipe: recipe.clone(),
            parameter_offset: plan.slab.offset(index),
        });
    }
    let binding_creation = binding_cache.creation();
    // 借用键先销毁再移动资源owner；共享BG仍由各BoundRecipe持有，票据合同不变。
    drop(binding_cache);
    CookScratch {
        binding_creation,
        bound_recipes,
        pipelines,
        panorama,
        source_cube,
        projection_radiance,
        projection_directions,
        slab,
        plan,
        output_leases: [
            version.diffuse.lease.clone(),
            version.prefilter.lease.clone(),
            version.dfg.binding.lease.clone(),
        ],
    }
}
