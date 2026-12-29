//! 两次独立提交，第二次应有真实跨提交命中。另用大量异页、同页并发与超域格点比较原始投影。
use crate::canvas_wgpu::scene::gpu_tests::visibility::read_buffer;

#[test]
#[ignore = "需要真实 GPU 设备"]
fn lattice_survives_two_submissions_and_matches_raw_taps() {
    for two_way in [false, true] {
        check_pages(two_way, false);
    }
}
#[test]
#[ignore = "真实 GPU 对照只读格点与原始解析式"]
fn immutable_lattice_survives_cancel_and_two_submissions() {
    check_pages(false, true);
}
fn check_pages(two_way: bool, immutable: bool) {
    let (device, queue) = super::super::gpu_probe::device();
    let mut src = super::terrain_prelude();
    src.push_str("@group(0) @binding(1) var<storage,read_write> counts:array<atomic<u32>,3>;\n");
    if immutable {
        src.push_str(
            &include_str!("../../../../surface_outputs/phase_pages/lookup.wgsl")
                .replace("@group(2) @binding(15)", "@group(0) @binding(0)")
                .replace(
                    "let pair=ag_grid",
                    "atomicAdd(&counts[0],1u);let pair=ag_grid",
                ),
        );
    } else {
        src.push_str(
            &include_str!("../../../../surface_outputs/phase_pages.wgsl")
                .replace(
                    "const ag_two_way = false;",
                    &format!("const ag_two_way = {two_way};"),
                )
                .replace("@group(2) @binding(15)", "@group(0) @binding(0)")
                .replace(
                    "let shift = vec2f(vec2u(a,b)",
                    "atomicAdd(&counts[0],1u);let shift = vec2f(vec2u(a,b)",
                ),
        );
    }
    src.push_str(
        r#"
@compute @workgroup_size(64) fn main(@builtin(global_invocation_id) gid:vec3u) {
    let k=i32(gid.x);
    var id=vec2i(k%128-64,k/128-64);
    if k>=16384 {id=vec2i(k*8,-k*8);}
    if k>=32768 {id=vec2i(-1,2);}
    if k>=49152 {id=vec2i(-900000,k);}
    let uv=vec2f(f32(k)/4096.0,-0.231);
    let a=ag_resident_tap(uv,id,vec2f(0.5,0.0),0.015625,vec2f(0.0002));
    let b=ag_terrain_tap(uv,id,vec2f(0.5,0.0),0.015625,vec2f(0.0002));
    if any(a.coordinate!=b.coordinate) || (a.seed&3u)!=(b.seed&3u) {atomicAdd(&counts[1],1u);}
    atomicAdd(&counts[2],1u);
}"#,
    );
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(src.into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let alloc = |size| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    };
    let pages = alloc(if immutable {
        4096 * 2048 * 8
    } else {
        4096 * 129 * 4
    });
    let init = immutable
        .then(|| crate::canvas_wgpu::scene::surface_outputs::test_producer(&device, &pages));
    // 不提交首条命令，下一次提交仍需正确完成初始化。
    if let Some(run) = &init {
        let mut discarded = device.create_command_encoder(&Default::default());
        run(&mut discarded);
    }
    let counts = alloc(12);
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: pages.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: counts.as_entire_binding(),
            },
        ],
    });
    // 前 16,384 个坐标互异，首次提交不可能命中。第二次不得靠同一次内的重复坐标证明复用。
    let mut warm = false;
    for groups in [256, 256, 1024] {
        let mut encoder = device.create_command_encoder(&Default::default());
        if let Some(run) = &init {
            run(&mut encoder);
        }
        encoder.clear_buffer(&counts, 0, None);
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(groups, 1, 1);
        }
        queue.submit([encoder.finish()]);
        let stats = read_buffer(&device, &queue, &counts, 0, 12);
        eprintln!("格点命中、差异、总数 {stats:?}");
        assert_eq!(&stats[1..], &[0, groups * 64]);
        if immutable {
            assert_eq!(stats[0], if groups == 256 { 16384 } else { 32768 });
        } else if groups == 256 {
            if !warm {
                assert_eq!(stats[0], 0);
            } else {
                assert!(stats[0] > 0);
            }
        }
        warm = true;
    }
}
