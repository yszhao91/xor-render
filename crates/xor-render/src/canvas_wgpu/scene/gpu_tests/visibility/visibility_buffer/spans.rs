//! 读回生产 WGSL 发出的每条命令。按覆盖集校验，不假定原子分配的顺序。
use super::*;
use wgpu::util::DeviceExt;

const N: usize = 256;
const STRIDE: usize = 8;

fn mask(i: usize) -> u64 {
    match i {
        0 | 128 => 0,
        1 => u64::MAX,
        2 => 0xaaaa_aaaa_5555_5555,
        3 => 0x8000_0001_8000_0001,
        4 => 0x0000_0001_8000_0000,
        _ => (i as u64)
            .wrapping_mul(0x9e37_79b9_7f4a_7c15)
            .rotate_right(i as u32),
    }
}

fn verify(scratch: &[u32], commands: &[u32]) {
    let mut seen = [0u64; N];
    for bin in [0, N / 2] {
        let count = scratch[3 * bin + 2] as usize;
        assert!(count > 0 && count <= STRIDE * N / 2);
        for dst in bin * STRIDE..bin * STRIDE + count {
            let args = &commands[5 * dst..][..5];
            let record = &scratch[3 * N + 2 * dst..][..2];
            let i = (record[1] >> 6) as usize;
            let start = record[1] & 63;
            assert!((bin..bin + N / 2).contains(&i));
            assert_eq!(record[0], i as u32 + 7);
            assert_eq!(
                args[1..],
                [1, (i as u32 % 128) * 192 + start * 3, 0, dst as u32]
            );
            assert!(args[0].is_multiple_of(3) && args[0] > 0);
            let size = args[0] / 3;
            assert!(start % 32 + size <= 32);
            let draw = ((1u64 << size) - 1) << start;
            assert_eq!(seen[i] & draw, 0, "同一三角形被重复提交");
            assert_ne!(draw & mask(i), 0, "整段都不可见");
            seen[i] |= draw;
        }
    }
    for (i, draw) in seen.iter().enumerate() {
        assert_eq!(mask(i) & !draw, 0, "遗漏胜者，组 {i}");
        if i <= 4 && i != 2 {
            assert_eq!(*draw, mask(i));
        }
    }
}

#[test]
#[ignore = "真实 Vulkan 设备，两物理页、断续位、跨字和全可见组的间接命令"]
fn visibility_span_device() {
    let (device, queue) = device();
    let rows: Vec<_> = (0..N as u32)
        .map(|i| [(i % 128) * 192, 192, i + 7, i / 128 * 128])
        .collect();
    let ids: Vec<_> = (0..N * 64)
        .map(|p| {
            let (i, t) = (p / 64, p % 64);
            if mask(i) & (1u64 << t) != 0 {
                [i as u32 + 1, t as u32]
            } else {
                [0, 0]
            }
        })
        .collect();
    let view = device
        .create_texture_with_data(
            &queue,
            &TextureDescriptor {
                label: None,
                size: Extent3d {
                    width: 128,
                    height: 128,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rg32Uint,
                usage: TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            util::TextureDataOrder::LayerMajor,
            bytemuck::cast_slice(&ids),
        )
        .create_view(&Default::default());
    let groups = device.create_buffer_init(&util::BufferInitDescriptor {
        label: None,
        usage: BufferUsages::STORAGE,
        contents: bytemuck::cast_slice(&rows),
    });
    let make = |words| {
        device.create_buffer(&BufferDescriptor {
            label: None,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC,
            size: (words * 4) as u64,
            mapped_at_creation: false,
        })
    };
    let scratch = make(N * (3 + STRIDE * 2));
    let commands = make(N * STRIDE * 5);
    let shader = device.create_shader_module(ShaderModuleDescriptor {
        label: None,
        source: ShaderSource::Wgsl(
            include_str!("../../../surface_outputs/replay/compact.wgsl").into(),
        ),
    });
    let mut e = device.create_command_encoder(&Default::default());
    for (entry, bindings, x, y) in [
        ("mark", &[0, 2][..], 16, 16),
        ("emit", &[1, 2, 3][..], 4, 1),
    ] {
        let pipe = device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            cache: None,
        });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipe.get_bind_group_layout(0),
            entries: &bindings
                .iter()
                .map(|&binding| BindGroupEntry {
                    binding,
                    resource: match binding {
                        0 => BindingResource::TextureView(&view),
                        1 => groups.as_entire_binding(),
                        2 => scratch.as_entire_binding(),
                        _ => commands.as_entire_binding(),
                    },
                })
                .collect::<Vec<_>>(),
        });
        let mut pass = e.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipe);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(x, y, 1);
    }
    queue.submit([e.finish()]);
    let read = |b: &Buffer| super::super::read_buffer(&device, &queue, b, 0, b.size());
    verify(&read(&scratch), &read(&commands));
}
