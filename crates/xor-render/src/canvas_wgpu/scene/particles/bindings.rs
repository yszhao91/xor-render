//! 所有BG借同预付buffer/真实Surface；旧BG由编码保留原配对owner。
use super::{owner::ParticleBuffers, programs::ParticlePrograms};
pub(super) fn compute(
    device: &wgpu::Device,
    p: &ParticlePrograms,
    b: &ParticleBuffers,
) -> (wgpu::BindGroup, wgpu::BindGroup) {
    let simulate = make(
        device,
        &p.simulation_layout,
        &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: b.input.buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: b.output.buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: b.control.buffer.as_entire_binding(),
            },
        ],
    );
    let compact = make(
        device,
        &p.compact_layout,
        &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: b.output.buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: b.live.buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: b.indirect.buffer.as_entire_binding(),
            },
        ],
    );
    (simulate, compact)
}
pub(super) fn draw(
    device: &wgpu::Device,
    p: &ParticlePrograms,
    b: &ParticleBuffers,
    stride: u64,
    depth: &wgpu::TextureView,
    views: &crate::canvas_wgpu::views::FrameViewsPlan,
) -> Vec<wgpu::BindGroup> {
    views
        .views()
        .iter()
        .map(|v| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Xor particle original cropped raster view"),
                layout: &p.draw_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: b.output.buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: b.live.buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &b.view.buffer,
                            offset: u64::from(v.output_slot) * stride,
                            size: std::num::NonZeroU64::new(super::abi::VIEW_BYTES),
                        }),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(depth),
                    },
                ],
            })
        })
        .collect()
}

// 不同阶段的条目数组只在create调用内借用，不能让闭包推断成共同长期借用。
fn make(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    entries: &[wgpu::BindGroupEntry<'_>],
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Xor actual particle compute owners"),
        layout,
        entries,
    })
}
