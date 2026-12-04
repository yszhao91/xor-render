//! 每recipe实际布局与subresource视图；所有view只在完整准入后创建。
use super::{
    allocation,
    cache::HdrVersion,
    pipeline::CookPipelines,
    recipes::{Recipe, RecipeKind},
};
use std::num::NonZeroU64;

pub(super) struct RecipeBindings<'a> {
    pub panorama: &'a wgpu::TextureView,
    pub source_cube: &'a wgpu::Texture,
    pub projection_radiance: &'a wgpu::TextureView,
    pub projection_directions: &'a wgpu::TextureView,
    pub version: &'a HdrVersion,
    pub slab: &'a wgpu::Buffer,
    pub pano_sampler: &'a wgpu::Sampler,
    pub pipelines: &'a CookPipelines,
}

impl RecipeBindings<'_> {
    pub(super) fn create(&self, device: &wgpu::Device, recipe: &Recipe) -> wgpu::BindGroup {
        if matches!(recipe.kind, RecipeKind::Projection | RecipeKind::Diffuse) {
            return self.create_grid(device, recipe);
        }
        let mip = recipe.params.counts_origin[3];
        let source_mip = recipe.params.extent_face_mip[3];
        let source_view;
        let (source, sampler, bind_layout) = match recipe.kind {
            RecipeKind::Convert => (
                Some(self.panorama),
                Some(self.pano_sampler),
                &self.pipelines.pano_layout,
            ),
            RecipeKind::Mips => {
                // 精确单mip view避免同一scope同时声明目标mip的读写。
                source_view = allocation::single_mip_view(
                    self.source_cube,
                    source_mip,
                    wgpu::TextureViewDimension::Cube,
                );
                (
                    Some(&source_view),
                    Some(&self.version.sampler),
                    &self.pipelines.cube_layout,
                )
            }
            RecipeKind::Prefilter => {
                source_view = self.source_cube.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::Cube),
                    ..Default::default()
                });
                (
                    Some(&source_view),
                    Some(&self.version.sampler),
                    &self.pipelines.cube_layout,
                )
            }
            RecipeKind::Dfg => (None, None, &self.pipelines.dfg_layout),
            RecipeKind::Projection | RecipeKind::Diffuse => unreachable!(),
        };
        let target = match recipe.kind {
            RecipeKind::Convert | RecipeKind::Mips => self.source_cube,
            RecipeKind::Prefilter => &self.version.prefilter.texture,
            RecipeKind::Dfg => &self.version.dfg.binding.texture,
            RecipeKind::Projection | RecipeKind::Diffuse => unreachable!(),
        };
        let storage_dimension = if recipe.kind == RecipeKind::Dfg {
            wgpu::TextureViewDimension::D2
        } else {
            wgpu::TextureViewDimension::D2Array
        };
        let target_view = allocation::single_mip_view(target, mip, storage_dimension);
        let mut entries = Vec::with_capacity(4);
        if let (Some(source), Some(sampler)) = (source, sampler) {
            entries.push(wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(source),
            });
            entries.push(wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            });
        }
        entries.push(wgpu::BindGroupEntry {
            binding: 2,
            resource: wgpu::BindingResource::TextureView(&target_view),
        });
        entries.push(self.parameters());
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(recipe.kind.label()),
            layout: bind_layout,
            entries: &entries,
        })
    }

    fn create_grid(&self, device: &wgpu::Device, recipe: &Recipe) -> wgpu::BindGroup {
        let projection = recipe.kind == RecipeKind::Projection;
        let source_view = projection.then(|| {
            allocation::single_mip_view(
                self.source_cube,
                recipe.params.extent_face_mip[3],
                wgpu::TextureViewDimension::D2Array,
            )
        });
        let target_view = (!projection).then(|| {
            allocation::single_mip_view(
                &self.version.diffuse.texture,
                recipe.params.counts_origin[3],
                wgpu::TextureViewDimension::D2Array,
            )
        });
        let (first, second, third, layout) = if projection {
            (
                source_view.as_ref().expect("Projection有精确source32 view"),
                self.projection_directions,
                self.projection_radiance,
                &self.pipelines.projection_layout,
            )
        } else {
            (
                self.projection_radiance,
                self.projection_directions,
                target_view.as_ref().expect("Diffuse有实际目标view"),
                &self.pipelines.diffuse_layout,
            )
        };
        let entries = [
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(first),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(second),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(third),
            },
            self.parameters(),
        ];
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(recipe.kind.label()),
            layout,
            entries: &entries,
        })
    }

    fn parameters(&self) -> wgpu::BindGroupEntry<'_> {
        wgpu::BindGroupEntry {
            binding: 3,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: self.slab,
                offset: 0,
                size: NonZeroU64::new(64),
            }),
        }
    }
}
