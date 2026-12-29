//! 设备级常量格点。调度参数和格点在同一命令流里初始化，取消提交不会误报已生成。
use crate::production::RenderWorkStats;
pub(super) const SIZE: u64 = 4096 * 2048 * 8;
pub(in crate::canvas_wgpu::scene::surface_outputs) struct Producer {
    pipeline: wgpu::ComputePipeline,
    group: wgpu::BindGroup,
    args: wgpu::Buffer,
}

fn source() -> String {
    let mut src = xor_asset::terrain_substrate_shader_library();
    let stochastic = include_str!("../../material_programs/source/terrain/stochastic.wgsl");
    let shift = stochastic
        .split_once("fn ag_terrain_shift(")
        .unwrap()
        .1
        .split_once("fn ag_terrain_shifted_tap")
        .unwrap()
        .0;
    src.push_str("fn ag_terrain_shift(");
    src.push_str(shift);
    src.push_str(
        r#"
@group(0) @binding(0) var<storage,read_write> cells:array<vec2u>;
@compute @workgroup_size(16,8)
fn populate(@builtin(global_invocation_id) gid:vec3u) {
    let xy=gid.xy-vec2u(2048,1024);
    let seed=ag_terrain_hash(xy.x+ag_terrain_hash(xy.y));
    let bits=vec2u(ag_terrain_shift(seed)*16777216.0);
    cells[gid.x+gid.y*4096u]=bits|vec2u((seed&3u)<<24u,0u);
}
"#,
    );
    src
}
impl Producer {
    pub(super) fn new(device: &wgpu::Device, buffer: &wgpu::Buffer) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor immutable terrain lattice"),
            source: wgpu::ShaderSource::Wgsl(source().into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Xor generate terrain lattice once"),
            layout: None,
            module: &shader,
            entry_point: Some("populate"),
            compilation_options: Default::default(),
            cache: None,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor terrain lattice producer"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        let args = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor terrain dispatch once"),
            size: 12,
            usage: wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: true,
        });
        args.slice(..)
            .get_mapped_range_mut()
            .slice(..)
            .copy_from_slice(bytemuck::cast_slice(&[256u32, 256, 1]));
        args.unmap();
        Self {
            pipeline,
            group,
            args,
        }
    }
    pub(in crate::canvas_wgpu::scene::surface_outputs) fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        work: &mut RenderWorkStats,
    ) {
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Xor populate terrain lattice"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.group, &[]);
            pass.dispatch_workgroups_indirect(&self.args, 0);
        }
        // 后续提交的三维组数均为零。设备恢复会重新创建参数和内容。
        encoder.clear_buffer(&self.args, 0, None);
        work.compute_dispatches += 1;
        work.pipeline_bind_calls += 1;
        work.resource_bind_calls += 1;
    }
}

#[test]
fn immutable_producer_uses_asset_hash_and_shift() {
    let src = source();
    let m = wgpu::naga::front::wgsl::parse_str(&src)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&m)
    .unwrap();
    assert_eq!(SIZE, 256 * 16 * 256 * 8 * 8);
}
