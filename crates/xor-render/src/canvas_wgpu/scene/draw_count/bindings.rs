//! 绑定只创建一次，并由GpuDrawCount同时保存全部真实Buffer和lease。
use super::compute::DrawCountProgram;

pub(super) fn create(
    program: &DrawCountProgram,
    source: &wgpu::Buffer,
    buffers: &[wgpu::Buffer; 7],
) -> wgpu::BindGroup {
    let mut entries = Vec::with_capacity(8);
    for (binding, buffer) in [
        source,
        &buffers[0],
        &buffers[1],
        &buffers[2],
        &buffers[3],
        &buffers[4],
    ]
    .into_iter()
    .enumerate()
    {
        entries.push(wgpu::BindGroupEntry {
            binding: binding as u32,
            resource: buffer.as_entire_binding(),
        });
    }
    for (binding, index, size) in [(6, 5, 112), (7, 6, 16)] {
        entries.push(wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &buffers[index],
                offset: 0,
                size: std::num::NonZeroU64::new(size),
            }),
        });
    }
    program
        .device()
        .create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor paired source/output draw-count bindings"),
            layout: &program.layout,
            entries: &entries,
        })
}
