//! 真实场景组0；默认与Wind布局分开，FS/动态偏移保持。
use crate::canvas_wgpu::scene::SCENE_PARAMS_SIZE;
use std::num::NonZeroU64;
pub(in crate::canvas_wgpu::scene::pipeline) fn uniform_layout(
    device: &wgpu::Device,
) -> wgpu::BindGroupLayout {
    uniform_layout_with_wind(device, false)
}
pub(in crate::canvas_wgpu::scene) fn uniform_layout_with_wind(
    device: &wgpu::Device,
    wind: bool,
) -> wgpu::BindGroupLayout {
    let mut entries = vec![wgpu::BindGroupLayoutEntry {
        binding: 0,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: NonZeroU64::new(SCENE_PARAMS_SIZE),
        },
        count: None,
    }];
    if crate::canvas_wgpu::scene::instance_binding::storage_instances(device) {
        entries.extend(
            crate::canvas_wgpu::scene::gpu_scene::TABLE_STRIDES
                .into_iter()
                .enumerate()
                .map(|(index, stride)| wgpu::BindGroupLayoutEntry {
                    binding: index as u32 + 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: NonZeroU64::new(stride),
                    },
                    count: None,
                }),
        );
        entries.extend([(5, 64), (6, 4)].into_iter().map(|(binding, size)| {
            wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(size),
                },
                count: None,
            }
        }));
    }
    if crate::canvas_wgpu::scene::cloud_volume::supported(&device.limits()) {
        entries.push(crate::canvas_wgpu::scene::cloud_volume::layout_entry());
    }
    if crate::canvas_wgpu::scene::shelter::supported(&device.limits()) {
        entries.push(crate::canvas_wgpu::scene::shelter::layout_entry());
    }
    if wind {
        entries.push(crate::canvas_wgpu::scene::wind::layout::entry());
    }
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor production scene uniform layout"),
        entries: &entries,
    })
}
