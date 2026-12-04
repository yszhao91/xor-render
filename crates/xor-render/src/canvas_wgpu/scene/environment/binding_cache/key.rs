//! 借用不可变真实identity与完整view范围；缓存值按这个同一键创建，避免描述漂移。
use super::super::{recipe_bindings::RecipeBindings, recipes::Recipe};
use super::shape::{BindingShape, LayoutRole, SamplerRole, TextureRole, ViewShape};
use std::num::NonZeroU64;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct ViewRange {
    dimension: wgpu::TextureViewDimension,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
    aspect: wgpu::TextureAspect,
    first_mip: u32,
    mip_count: u32,
    first_layer: u32,
    layer_count: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum ViewKey<'a> {
    /// 已有view identity本身封存其真实子范围；不同view即使同texture也不误合并。
    Existing(&'a wgpu::TextureView),
    Exact {
        texture: &'a wgpu::Texture,
        range: ViewRange,
    },
}

impl ViewKey<'_> {
    fn create(self) -> wgpu::TextureView {
        match self {
            Self::Existing(view) => view.clone(),
            Self::Exact { texture, range } => texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("Xor scratch shared exact Cook view"),
                dimension: Some(range.dimension),
                format: Some(range.format),
                usage: Some(range.usage),
                aspect: range.aspect,
                base_mip_level: range.first_mip,
                mip_level_count: Some(range.mip_count),
                base_array_layer: range.first_layer,
                array_layer_count: Some(range.layer_count),
            }),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct CookBindingKey<'a> {
    layout: &'a wgpu::BindGroupLayout,
    textures: [Option<ViewKey<'a>>; 3],
    sampler: Option<&'a wgpu::Sampler>,
    slab: &'a wgpu::Buffer,
    buffer_offset: u64,
    buffer_size: u64,
}

impl<'a> CookBindingKey<'a> {
    pub(super) fn new(input: &RecipeBindings<'a>, recipe: &Recipe) -> Self {
        let shape = BindingShape::for_recipe(recipe);
        let layout = match shape.layout {
            LayoutRole::Panorama => &input.pipelines.pano_layout,
            LayoutRole::Cube => &input.pipelines.cube_layout,
            LayoutRole::Projection => &input.pipelines.projection_layout,
            LayoutRole::Diffuse => &input.pipelines.diffuse_layout,
            LayoutRole::Dfg => &input.pipelines.dfg_layout,
        };
        Self {
            layout,
            textures: shape
                .textures
                .map(|view| view.map(|view| view_key(input, view))),
            sampler: shape.sampler.map(|role| match role {
                SamplerRole::Panorama => input.pano_sampler,
                SamplerRole::Cube => &input.version.sampler,
            }),
            slab: input.slab,
            buffer_offset: 0,
            buffer_size: 64,
        }
    }

    pub(super) fn create(self, device: &wgpu::Device, label: &str) -> wgpu::BindGroup {
        let views = self.textures.map(|view| view.map(ViewKey::create));
        let mut entries = Vec::with_capacity(4);
        for (index, view) in views.iter().enumerate() {
            if let Some(view) = view {
                entries.push(wgpu::BindGroupEntry {
                    binding: index as u32,
                    resource: wgpu::BindingResource::TextureView(view),
                });
            } else if index == 1 {
                if let Some(sampler) = self.sampler {
                    entries.push(wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    });
                }
            }
        }
        entries.push(wgpu::BindGroupEntry {
            binding: 3,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: self.slab,
                offset: self.buffer_offset,
                size: NonZeroU64::new(self.buffer_size),
            }),
        });
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: self.layout,
            entries: &entries,
        })
    }
}

fn view_key<'a>(input: &RecipeBindings<'a>, view: ViewShape) -> ViewKey<'a> {
    let texture = match view.resource {
        TextureRole::Panorama => return ViewKey::Existing(input.panorama),
        TextureRole::Radiance => return ViewKey::Existing(input.projection_radiance),
        TextureRole::Directions => return ViewKey::Existing(input.projection_directions),
        TextureRole::SourceCube => input.source_cube,
        TextureRole::Diffuse => &input.version.diffuse.texture,
        TextureRole::Prefilter => &input.version.prefilter.texture,
        TextureRole::Dfg => &input.version.dfg.binding.texture,
    };
    ViewKey::Exact {
        texture,
        range: ViewRange {
            dimension: view.dimension,
            format: texture.format(),
            usage: texture.usage(),
            aspect: wgpu::TextureAspect::All,
            first_mip: view.first_mip,
            mip_count: view
                .mip_count
                .unwrap_or(texture.mip_level_count() - view.first_mip),
            first_layer: view.first_layer,
            layer_count: view.layer_count,
        },
    }
}
