//! 仅reference重绑；原Full纹理、参数和288B owner/票据全部保持原生产身份。
use super::{bindings::resolve_slots, MaterialGpuCache};
use std::collections::HashMap;
use std::num::NonZeroU64;

impl MaterialGpuCache {
    pub(in crate::canvas_wgpu::scene) fn test_reference_samplers(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        firsts: &HashMap<String, u32>,
    ) -> Vec<wgpu::Sampler> {
        let mut retained = Vec::new();
        for (key, material) in &mut self.materials {
            let textures = key.textures();
            assert!(
                key.samplers.iter().all(|d| d.is_default()),
                "此E52参考仅用于缺省作者sampler"
            );
            // 同源alias按实际asset key解析，不使用另一槽作者的first。
            let selected = resolve_slots(&textures, |name, _| {
                name.and_then(|name| firsts.get(name)).copied().unwrap_or(0)
            });
            let samplers = selected.map(|first| {
                device.create_sampler(&wgpu::SamplerDescriptor {
                    label: Some("E52 独立Full来源LOD clamp"),
                    address_mode_u: wgpu::AddressMode::Repeat,
                    address_mode_v: wgpu::AddressMode::Repeat,
                    address_mode_w: wgpu::AddressMode::Repeat,
                    mag_filter: wgpu::FilterMode::Linear,
                    min_filter: wgpu::FilterMode::Linear,
                    mipmap_filter: wgpu::MipmapFilterMode::Linear,
                    lod_min_clamp: first as f32,
                    lod_max_clamp: 32.0,
                    anisotropy_clamp: 1,
                    ..Default::default()
                })
            });
            let slots = resolve_slots(&textures, |name, fallback| {
                self.textures.binding(name, fallback)
            });
            assert!(
                slots.iter().all(|slot| slot.sampling_scale == [1.0; 2]),
                "reference必须是Full原作者资源"
            );
            let storage = material._uniform.is_none();
            let parameters = material
                ._uniform
                .as_ref()
                .unwrap_or_else(|| &self.parameters.as_ref().unwrap().buffer);
            let mut entries = vec![wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: parameters,
                    offset: 0,
                    size: if storage {
                        None
                    } else {
                        NonZeroU64::new(
                            crate::canvas_wgpu::scene::materials::MaterialParameters::BYTE_SIZE,
                        )
                    },
                }),
            }];
            entries.extend(
                slots
                    .iter()
                    .enumerate()
                    .map(|(index, slot)| wgpu::BindGroupEntry {
                        binding: index as u32 + 1,
                        resource: wgpu::BindingResource::TextureView(slot.view),
                    }),
            );
            entries.push(wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::Sampler(&self.textures.sampler),
            });
            entries.push(wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &material.sampling.buffer,
                    offset: 0,
                    size: NonZeroU64::new(288),
                }),
            });
            entries.extend(
                key.samplers[1..]
                    .iter()
                    .enumerate()
                    .map(|(index, descriptor)| wgpu::BindGroupEntry {
                        binding: index as u32 + 8,
                        resource: wgpu::BindingResource::Sampler(
                            self.textures.material_sampler(*descriptor),
                        ),
                    }),
            );
            entries.extend(samplers.iter().enumerate().map(|(index, sampler)| {
                wgpu::BindGroupEntry {
                    binding: index as u32 + 12,
                    resource: wgpu::BindingResource::Sampler(sampler),
                }
            }));
            material.bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("E52 实际Full材质reference BG"),
                layout,
                entries: &entries,
            });
            retained.extend(samplers);
        }
        retained
    }
}
