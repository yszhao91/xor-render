//! group2只绑定同一实际阴影owner和完整环境快照。
use super::*;
pub(super) fn create(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    shadow: ShadowFamilyRef<'_>,
    environment: Option<EnvironmentBindingSnapshot>,
    csm: Option<ShadowUniformBindingSnapshot>,
) -> FamilyLightingBindings {
    create_with_effects(
        device,
        layout,
        sampler,
        shadow,
        environment,
        csm,
        Default::default(),
    )
}
pub(super) fn create_with_effects(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    shadow: ShadowFamilyRef<'_>,
    environment: Option<EnvironmentBindingSnapshot>,
    csm: Option<ShadowUniformBindingSnapshot>,
    effects: effects::LightingEffects,
) -> FamilyLightingBindings {
    let mut entries = vec![
        wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(shadow.view),
        },
        wgpu::BindGroupEntry {
            binding: 1,
            resource: wgpu::BindingResource::Sampler(sampler),
        },
    ];
    if let Some(environment) = &environment {
        for (binding, view) in [
            (2, &environment.diffuse.view),
            (3, &environment.prefilter.view),
            (4, &environment.dfg.view),
        ] {
            entries.push(wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            });
        }
        entries.push(wgpu::BindGroupEntry {
            binding: 5,
            resource: wgpu::BindingResource::Sampler(&environment.sampler),
        });
        entries.push(wgpu::BindGroupEntry {
            binding: 6,
            resource: environment.params.buffer.as_entire_binding(),
        });
    }
    if let Some(csm) = &csm {
        entries.push(wgpu::BindGroupEntry {
            binding: 7,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: csm.buffer(),
                offset: 0,
                size: std::num::NonZeroU64::new(400),
            }),
        });
    }
    if let Some(sheen) = &effects.sheen {
        for (binding, view) in [(8, &sheen.cube.view), (9, &sheen.energy.view)] {
            entries.push(wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            });
        }
    }
    if let Some(ao) = &effects.ao {
        if effects.mode == 2 && super::super::cloud_volume::solar_supported(&device.limits()) {
            entries.push(wgpu::BindGroupEntry {
                binding: 15,
                resource: wgpu::BindingResource::TextureView(
                    ao.solar.as_ref().map_or(ao.view(), |v| &v.0),
                ),
            });
        }
        if effects.mode == 2 && super::super::surface_memo::supported(&device.limits()) {
            for i in 0..3 {
                entries.push(wgpu::BindGroupEntry {
                    binding: 16 + i as u32,
                    resource: wgpu::BindingResource::TextureView(
                        ao.memo.as_ref().map_or(ao.view(), |a| &a[i].0),
                    ),
                });
            }
        }
        entries.push(wgpu::BindGroupEntry {
            binding: 10,
            resource: wgpu::BindingResource::TextureView(ao.view()),
        });
    }
    if let Some(local) = &effects.local_shadows {
        entries.push(wgpu::BindGroupEntry {
            binding: 11,
            resource: wgpu::BindingResource::TextureView(local.view()),
        });
        entries.push(wgpu::BindGroupEntry {
            binding: 12,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: local.lookup_buffer(),
                offset: 0,
                size: std::num::NonZeroU64::new(3344),
            }),
        });
    }
    if let Some(probes) = &effects.probes {
        for (slot, cube) in probes.cubes.iter().enumerate() {
            entries.push(wgpu::BindGroupEntry {
                binding: 13 + slot as u32,
                resource: wgpu::BindingResource::TextureView(&cube.view),
            });
        }
    }
    let view_offsets = effects.local_shadows.as_ref().map(|local| {
        Box::new(std::array::from_fn(|slot| {
            csm.as_ref()
                .map_or([local.dynamic_offset(slot as u32), 0], |u| {
                    [u.dynamic_offset(), local.dynamic_offset(slot as u32)]
                })
        }))
    });
    let dynamic_offsets = csm
        .as_ref()
        .map(|u| vec![u.dynamic_offset()])
        .unwrap_or_default();
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Xor owned shadow family and HDR environment"),
        layout,
        entries: &entries,
    });
    FamilyLightingBindings {
        group,
        shadow: shadow.view.clone(),
        environment,
        shadow_lease: shadow.lease.clone(),
        csm,
        dynamic_offsets,
        view_offsets,
        effects,
    }
}
