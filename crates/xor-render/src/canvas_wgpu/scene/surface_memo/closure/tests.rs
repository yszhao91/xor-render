//! 实际 GPU 穷举全部标志组合、两种朝向和绘制编号边界。端点可精确还原，非端点超过三槽必须拒绝。
use crate::canvas_wgpu::scene::gpu_tests::{runtime_support::device, visibility::read_buffer};

fn source() -> String {
    let packet = &super::WRITE[super::WRITE.find("var bits=").unwrap()..];
    let access = &super::BINDINGS[super::BINDINGS.find("fn memo_scalar").unwrap()..];
    format!(
        r#"
struct Record {{albedo_metal:vec4f,direction_rough:vec4f,memo_key:vec4f}}
struct Pixel {{position:vec4f}}
@group(0) @binding(0) var<storage,read_write> rows:array<vec4f>;
{access}
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id:vec3u) {{
    let i=id.x;
    let front=(i&64u)==0u;
    let draw_id=array<u32,4>(0u,131071u,131072u,16777215u)[(i>>7u)&3u];
    let endpoints=i>>9u;
    let memo_metal=select(0.0,select(0.125,1.0,(endpoints&1u)!=0u),(i&1u)!=0u);
    let memo_ao=select(1.0,select(0.25,0.0,(endpoints&2u)!=0u),(i&2u)!=0u);
    let thin=select(0.0,select(0.375,1.0,(endpoints&4u)!=0u),(i&4u)!=0u);
    let weather_wetness=select(0.0,select(0.5,1.0,(endpoints&8u)!=0u),(i&8u)!=0u);
    let ground_exposure=select(1.0,select(0.625,0.0,(endpoints&16u)!=0u),(i&16u)!=0u);
    let weather_sky_visibility=select(1.0,select(0.75,0.0,(endpoints&32u)!=0u),(i&32u)!=0u);
    let input=Pixel(vec4f(0.25));
    let memo_base=vec3f(0.5);
    let normal=vec3f(1.0,0.0,0.0);
    let roughness=0.1;
    var result:Record;
    {{
    {packet}
    let tag=result.memo_key;
    let key=bitcast<u32>(tag.z);
    let extra=vec3f(result.albedo_metal.w,tag.x,tag.w);
    rows[i*2u]=vec4f(tag.z,f32(memo_draw(key)),memo_scalar(extra,key,1u,0.0),memo_scalar(extra,key,2u,1.0));
    rows[i*2u+1u]=vec4f(memo_scalar(extra,key,4u,0.0),memo_scalar(extra,key,8u,0.0),
        memo_scalar(extra,key,16u,1.0),memo_scalar(extra,key,32u,1.0));
}}"#
    )
}

#[test]
#[ignore = "需要真实设备，覆盖全部标志和回退组合"]
fn opaque_packet_gpu_preserves_scalars_and_rejects_overflow() {
    let (device, queue) = device(false);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("同帧材质标志穷举"),
        source: wgpu::ShaderSource::Wgsl(source().into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let bytes = 32768 * 32;
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: bytes,
        usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: output.as_entire_binding(),
        }],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(512, 1, 1);
    }
    queue.submit([encoder.finish()]);
    let data = read_buffer(&device, &queue, &output, 0, bytes);
    for (i, row) in bytemuck::cast_slice::<_, f32>(&data)
        .as_chunks::<8>()
        .0
        .iter()
        .enumerate()
    {
        let bits = i & 63;
        let draw = [0, 131071, 131072, 16777215][(i >> 7) & 3];
        let endpoints = (i >> 9) & bits;
        let extended = bits.count_ones() > 3 && draw < 131072;
        if (bits & !if extended { endpoints } else { 0 }).count_ones() > 3 {
            assert_eq!(row[0], 0.);
            continue;
        }
        assert!(row[0].is_normal());
        assert_eq!(row[0].is_sign_negative(), i & 64 != 0);
        assert_eq!(row[1], draw as f32, "绘制号 {i}");
        if !extended {
            assert_eq!(
                row[0].abs().to_bits() - 0x0080_0000,
                (draw << 6) | bits as u32
            );
        }
        for (k, v) in [0., 1., 0., 0., 1., 1.].into_iter().enumerate() {
            assert_eq!(
                row[2 + k],
                if bits & (1 << k) == 0 {
                    v
                } else if endpoints & (1 << k) != 0 {
                    1. - v
                } else {
                    (k + 1) as f32 / 8.
                }
            );
        }
    }
}
