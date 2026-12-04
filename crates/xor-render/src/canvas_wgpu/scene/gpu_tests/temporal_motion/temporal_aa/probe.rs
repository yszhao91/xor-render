//! 不给生产Uniform加COPY_SRC：独立Compute只读取真实256B绑定并保存晚填metadata。
use super::*;
use std::num::NonZeroU64;

pub(super) fn encode(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    inputs: &TemporalColorBindingsSnapshot,
) -> wgpu::Buffer {
    let source = format!(
        "{}\n{}",
        include_str!("../../../post/temporal_aa/input.wgsl"),
        r#"
@group(0) @binding(11) var<storage,read_write> observed: array<vec4<u32>>;
@compute @workgroup_size(1) fn observe_actual_late() {
    let base = taa.flags.z * 4u;
    observed[base] = taa.flags;
    observed[base+1u] = bitcast<vec4<u32>>(taa.jitter);
    observed[base+2u] = bitcast<vec4<u32>>(taa.previous_rect);
    observed[base+3u] = bitcast<vec4<u32>>(taa.previous_depth_params);
}
"#
    );
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("E69 actual late metadata reader"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("E69 actual late metadata reader"),
        layout: None,
        module: &shader,
        entry_point: Some("observe_actual_late"),
        compilation_options: Default::default(),
        cache: None,
    });
    let result = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("E69 test observation only"),
        size: 16 * 64,
        mapped_at_creation: false,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
    });
    let groups = [0, 1].map(|slot| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("E69 actual late256 read binding"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 10,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: inputs.late_uniform(),
                        offset: u64::from(inputs.view_offset(slot)),
                        size: NonZeroU64::new(256),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 11,
                    resource: result.as_entire_binding(),
                },
            ],
        })
    });
    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
        label: Some("E69 observe actual private late flags"),
        timestamp_writes: None,
    });
    pass.set_pipeline(&pipeline);
    for group in &groups {
        pass.set_bind_group(0, group, &[]);
        pass.dispatch_workgroups(1, 1, 1);
    }
    drop(pass);
    result
}
