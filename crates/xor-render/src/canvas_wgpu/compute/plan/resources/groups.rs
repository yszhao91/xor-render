//! BGL实例装配复用原绑定投影；附件/普通纹理只提供真实View借用。
use super::*;
pub(in crate::canvas_wgpu::compute) fn create(
    device: &wgpu::Device,
    layouts: &[wgpu::BindGroupLayout],
    bindings: &[super::super::super::request::BindingShape],
    buffers: &[BufferOwner],
    views: &[wgpu::TextureView],
    samplers: &[wgpu::Sampler],
) -> Vec<wgpu::BindGroup> {
    layouts
        .iter()
        .enumerate()
        .map(|(group, layout)| {
            let entries = bindings
                .iter()
                .filter(|b| b.group as usize == group)
                .map(|b| wgpu::BindGroupEntry {
                    binding: b.binding,
                    resource: match b.resource {
                        BoundResource::Buffer {
                            index,
                            offset,
                            size,
                        } => wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &buffers[index].buffer,
                            offset,
                            size: std::num::NonZeroU64::new(size),
                        }),
                        BoundResource::Texture { view_index, .. } => {
                            wgpu::BindingResource::TextureView(&views[view_index])
                        }
                        BoundResource::Sampler { index } => {
                            wgpu::BindingResource::Sampler(&samplers[index])
                        }
                    },
                })
                .collect::<Vec<_>>();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Xor Compute binding resource version"),
                layout,
                entries: &entries,
            })
        })
        .collect()
}
