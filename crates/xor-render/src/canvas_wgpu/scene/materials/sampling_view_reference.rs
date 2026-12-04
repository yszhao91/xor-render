//! 独立作者288B与两种实际参考View；FullView仅观察，作者裁尾纹理供严格参考。
use super::{
    bindings::resolve_slots,
    sampling::{SamplingKey, SamplingOwner},
    MaterialGpuCache,
};
use crate::{
    canvas_wgpu::resource_budget::{ResourceBudget, ResourceLease},
    production::RenderAssetSnapshot,
};
use std::{collections::HashMap, num::NonZeroU64, sync::Arc};

#[derive(Clone, Copy)]
enum ReferenceMode {
    FullView,
    AlreadyTail,
}

impl MaterialGpuCache {
    /// 保留原Full GPU资源tail View供诊断，不再声称Grad位级等价。
    pub(in crate::canvas_wgpu::scene) fn test_reference_views(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        assets: &RenderAssetSnapshot,
        firsts: &HashMap<String, u32>,
        budget: &ResourceBudget,
    ) -> Vec<(wgpu::TextureView, ResourceLease)> {
        self.test_reference_textures(
            device,
            layout,
            (assets, firsts),
            budget,
            ReferenceMode::FullView,
        )
    }

    /// 小纹理必须来自独立裁尾作者快照的正常Full上传；尺度仍按原作者计算。
    pub(in crate::canvas_wgpu::scene) fn test_reference_authored_tail(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        assets: &RenderAssetSnapshot,
        firsts: &HashMap<String, u32>,
        budget: &ResourceBudget,
    ) -> Vec<(wgpu::TextureView, ResourceLease)> {
        self.test_reference_textures(
            device,
            layout,
            (assets, firsts),
            budget,
            ReferenceMode::AlreadyTail,
        )
    }

    fn test_reference_textures(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        source: (&RenderAssetSnapshot, &HashMap<String, u32>),
        budget: &ResourceBudget,
        mode: ReferenceMode,
    ) -> Vec<(wgpu::TextureView, ResourceLease)> {
        let (assets, firsts) = source;
        let authored = assets
            .textures
            .iter()
            .map(|asset| {
                let first = firsts[&asset.key];
                let source = &asset.mips[0];
                let resident = &asset.mips[first as usize];
                let power = 2.0_f64.powi(first as i32);
                let scale = [
                    (f64::from(source.width) / (power * f64::from(resident.width))) as f32,
                    (f64::from(source.height) / (power * f64::from(resident.height))) as f32,
                ];
                (asset.key.as_str(), (first, asset, scale))
            })
            .collect::<HashMap<_, _>>();
        let keys = self
            .materials
            .keys()
            .map(|key| {
                let scales = resolve_slots(&key.textures(), |name, _| {
                    name.and_then(|name| authored.get(name))
                        .map_or([1.0; 2], |entry| entry.2)
                });
                (key.clone(), SamplingKey::from_slots(scales))
            })
            .collect::<HashMap<_, _>>();
        let mut owners = keys
            .values()
            .filter_map(|key| {
                self.sampling
                    .get(key)
                    .and_then(std::sync::Weak::upgrade)
                    .map(|owner| (*key, owner))
            })
            .collect::<HashMap<_, _>>();
        let mut signatures = keys.values().map(|key| key.signature()).collect::<Vec<_>>();
        signatures.sort_unstable();
        signatures.dedup();
        let new_keys = keys
            .values()
            .copied()
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .filter(|key| !owners.contains_key(key))
            .collect::<Vec<_>>();
        // 参考也受原scene_table账本约束；先整批准入，再COW重绑，不修改旧288B。
        let mut reservation = budget.reserve(new_keys.len() as u64 * 288).unwrap();
        for key in new_keys {
            owners.insert(
                key,
                SamplingOwner::create(device, key, reservation.lease(288).unwrap()),
            );
        }
        assert_eq!(reservation.remaining_bytes(), 0);
        let mut retained = Vec::new();
        for (key, material) in &mut self.materials {
            let slots = resolve_slots(&key.textures(), |name, fallback| {
                (
                    name.map(str::to_owned),
                    self.textures.binding(name, fallback),
                )
            });
            let views = slots.map(|(name, slot)| {
                assert_eq!(slot.sampling_scale, [1.0; 2], "参考必须先走正常Full上传");
                assert!(
                    material
                        .texture_leases
                        .iter()
                        .any(|lease| lease.same_allocation(slot.lease)),
                    "重绑View必须沿用原实际纹理票据"
                );
                let view = if let Some((first, asset, _)) =
                    name.as_deref().and_then(|name| authored.get(name))
                {
                    let texture = slot.view.texture();
                    let head = match mode {
                        ReferenceMode::FullView => &asset.mips[0],
                        ReferenceMode::AlreadyTail => &asset.mips[*first as usize],
                    };
                    let levels = match mode {
                        ReferenceMode::FullView => asset.mips.len(),
                        ReferenceMode::AlreadyTail => asset.mips.len() - *first as usize,
                    };
                    assert_eq!(
                        [texture.width(), texture.height()],
                        [head.width, head.height]
                    );
                    assert_eq!(texture.mip_level_count() as usize, levels);
                    assert_eq!(
                        texture.format(),
                        if asset.srgb {
                            wgpu::TextureFormat::Rgba8UnormSrgb
                        } else {
                            wgpu::TextureFormat::Rgba8Unorm
                        }
                    );
                    let begin = match mode {
                        ReferenceMode::FullView => 0,
                        ReferenceMode::AlreadyTail => *first as usize,
                    };
                    let fee = asset.mips[begin..]
                        .iter()
                        .map(|mip| u64::from(mip.width) * u64::from(mip.height) * 4)
                        .sum::<u64>();
                    assert_eq!(slot.lease.bytes(), fee, "View与原物理纹理收费一致");
                    match mode {
                        ReferenceMode::FullView => {
                            texture.create_view(&wgpu::TextureViewDescriptor {
                                label: Some("E52 原Full GPU资源tail View观察"),
                                base_mip_level: *first,
                                mip_level_count: Some(asset.mips.len() as u32 - *first),
                                ..Default::default()
                            })
                        }
                        ReferenceMode::AlreadyTail => slot.view.clone(),
                    }
                } else {
                    // 无槽/命名missing沿原bank View与scale1，不能按槽序号套另一个asset。
                    slot.view.clone()
                };
                retained.push((view.clone(), slot.lease.clone()));
                view
            });
            let sampling = owners[&keys[key]].clone();
            let storage = material._uniform.is_none();
            let parameters = material
                ._uniform
                .as_ref()
                .unwrap_or_else(|| &self.parameters.as_ref().unwrap().buffer);
            assert_eq!(parameters.size(), material.parameter_lease.bytes());
            assert_eq!(sampling.buffer.size(), sampling.lease.bytes());
            assert_eq!(sampling.lease.bytes(), 288);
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
                views
                    .iter()
                    .enumerate()
                    .map(|(index, view)| wgpu::BindGroupEntry {
                        binding: index as u32 + 1,
                        resource: wgpu::BindingResource::TextureView(view),
                    }),
            );
            entries.push(wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::Sampler(
                    self.textures.material_sampler(key.samplers[0]),
                ),
            });
            entries.push(wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &sampling.buffer,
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
            material.bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("E52 同生产12binding独立作者288B参考"),
                layout,
                entries: &entries,
            });
            material.sampling = sampling;
        }
        for (key, owner) in owners {
            self.sampling.insert(key, Arc::downgrade(&owner));
        }
        self.sampling.retain(|_, owner| owner.strong_count() != 0);
        self.sampling_layout = Arc::from(signatures);
        self.sampling_capacity = self.sampling_layout.len() as u64 * 288;
        let actual = self.test_sampling_owners();
        assert_eq!(
            self.sampling_capacity,
            actual.iter().map(|(buffer, _)| buffer.size()).sum::<u64>()
        );
        retained
    }
}
