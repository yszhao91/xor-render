//! ABI v8对象四表/Fragment参数与ABI v6属性；绑定强持逐视图Uniform原owner。

use super::{ScenePipelines, SCENE_PARAMS_SIZE};
use crate::canvas_wgpu::resource_budget::ResourceLease;
use std::num::NonZeroU64;
mod owned;
pub(in crate::canvas_wgpu::scene) use owned::SceneBindGroup;

pub(super) const INSTANCE_STRIDE: u64 = 144;

/// 只使用共享设备实际获准的限制，不根据适配器名称或未启用 feature 推断能力。
pub(super) fn storage_instances(device: &wgpu::Device) -> bool {
    let limits = device.limits();
    limits.max_storage_buffers_per_shader_stage >= 4
        && limits.max_bindings_per_bind_group >= 7
        && limits.max_storage_buffer_binding_size
            >= super::gpu_scene::TABLE_STRIDES[0]
                .max(super::materials::MaterialParameters::BYTE_SIZE)
}

pub(super) fn scene_bind_group(
    device: &wgpu::Device,
    pipelines: &ScenePipelines,
    uniforms: &super::view_uniforms::ViewUniforms,
    instances: &super::instance_buffers::InstanceBuffers,
) -> SceneBindGroup {
    lit_scene_bind_group(
        device,
        pipelines,
        uniforms,
        instances,
        &pipelines.light_placeholder,
        &pipelines.light_placeholder,
        None,
    )
}

/// 对象表与逐视口灯表共用一个场景绑定，保留直接/可见索引两条入口。
#[allow(clippy::too_many_arguments)]
pub(super) fn lit_scene_bind_group(
    device: &wgpu::Device,
    pipelines: &ScenePipelines,
    uniforms: &super::view_uniforms::ViewUniforms,
    instances: &super::instance_buffers::InstanceBuffers,
    lights: &wgpu::Buffer,
    mask: &wgpu::Buffer,
    lighting_leases: Option<[&ResourceLease; 2]>,
) -> SceneBindGroup {
    let mut entries = vec![wgpu::BindGroupEntry {
        binding: 0,
        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer: uniforms.buffer(),
            offset: 0,
            size: NonZeroU64::new(SCENE_PARAMS_SIZE),
        }),
    }];
    if let Some(buffers) = instances.storage_buffers() {
        entries.extend(buffers.into_iter().enumerate().map(|(index, buffer)| {
            wgpu::BindGroupEntry {
                binding: index as u32 + 1,
                resource: buffer.as_entire_binding(),
            }
        }));
        entries.push(wgpu::BindGroupEntry {
            binding: 5,
            resource: lights.as_entire_binding(),
        });
        entries.push(wgpu::BindGroupEntry {
            binding: 6,
            resource: mask.as_entire_binding(),
        });
    }
    if super::cloud_volume::supported(&device.limits()) {
        let buffer = pipelines
            .cloud_volume
            .as_ref()
            .map_or(&pipelines.light_placeholder, |v| &v.buffer);
        entries.push(wgpu::BindGroupEntry {
            binding: 8,
            resource: buffer.as_entire_binding(),
        });
    }
    if super::shelter::supported(&device.limits()) {
        let buffer = pipelines
            .shelter
            .as_ref()
            .map_or(&pipelines.light_placeholder, |v| &v.buffer);
        entries.push(wgpu::BindGroupEntry {
            binding: 9,
            resource: buffer.as_entire_binding(),
        });
    }
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Xor scene parameters and instance table"),
        layout: &pipelines.uniform_layout,
        entries: &entries,
    });
    let mut leases = instances
        .storage_leases()
        .map_or_else(Vec::new, |leases| leases.into_iter().cloned().collect());
    if let Some(cloud) = &pipelines.cloud_volume {
        leases.push(cloud.lease.clone());
    }
    if let Some(shelter) = &pipelines.shelter {
        leases.push(shelter.lease.clone());
    }
    if let Some(lighting) = lighting_leases {
        assert_eq!(lighting[0].bytes(), lights.size());
        assert_eq!(lighting[1].bytes(), mask.size());
        for lease in lighting {
            if !leases.iter().any(|old| old.same_allocation(lease)) {
                leases.push(lease.clone());
            }
        }
    }
    let buffers = entries
        .iter()
        .map(|entry| {
            let wgpu::BindingResource::Buffer(binding) = &entry.resource else {
                unreachable!("Scene G0仅原Buffer");
            };
            (
                entry.binding,
                binding.buffer.clone(),
                binding.offset,
                binding.size,
            )
        })
        .collect();
    SceneBindGroup::new(group, uniforms.clone(), leases, buffers)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn light_layers_instance_abi6_layout_matches_storage_contract() {
        use super::super::mesh::SceneInstance;
        assert_eq!(std::mem::size_of::<SceneInstance>() as u64, INSTANCE_STRIDE);
        assert_eq!(std::mem::offset_of!(SceneInstance, model), 0);
        assert_eq!(std::mem::offset_of!(SceneInstance, normal), 64);
        assert_eq!(std::mem::offset_of!(SceneInstance, tint), 112);
        assert_eq!(std::mem::offset_of!(SceneInstance, layer_data), 128);
        assert_eq!(
            SceneInstance::ATTRIBUTES[8].format,
            wgpu::VertexFormat::Uint32x4
        );
        assert_eq!(SceneInstance::ATTRIBUTES[8].shader_location, 13);
    }
}
