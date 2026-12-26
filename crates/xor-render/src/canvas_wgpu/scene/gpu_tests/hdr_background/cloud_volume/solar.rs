//! 从生产公式独立按原片元重算。计算探针为四邻点模拟真实 RGBA16F 往返，
//! 窗口另核对帧图、光场子区域、动态偏移和主图绑定。
use super::*;
use wgpu::util::DeviceExt;

#[test]
#[ignore = "实机：光空间云影与直射四点、回弹中点积分对照"]
fn solar_grid_matches_volume_over_wind_height_and_clipped_segments() {
    let gpu = super::super::super::scene_msaa::fixture::context();
    let device = gpu.device();
    let bank = assets(1, |x, y, z| {
        [
            (x * 13 + y * 31 + z * 53) as u8,
            0,
            (x * 57 + y * 19 + z * 11 + 7) as u8,
            0,
        ]
    });
    let bytes = &bank.textures[0].mips[0].rgba8;
    let mut pairs = vec![0; bytes.len()];
    crate::canvas_wgpu::scene::cloud_volume::packing::write_pairs(bytes, |offset, row| {
        pairs[offset..offset + row.len()].copy_from_slice(row)
    });
    let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: &pairs,
        usage: wgpu::BufferUsages::STORAGE,
    });
    const COUNT: u32 = 4096;
    let size = u64::from(COUNT) * 2 * 16;
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let read=include_str!("../../../cloud_volume/sun_read.wgsl")
        .replace("@group(2) @binding(15) var sun_grid: texture_2d<f32>;","")
        .replace("let v=textureLoad(sun_grid,p,0);","let t=sun_grid_entry(p-sun_grid_offset());let v=vec4<f32>(unpack2x16float(pack2x16float(t.xy)),unpack2x16float(pack2x16float(t.zw)));");
    let wgsl = [
        &include_str!("../../../shaders/scene_uniform.wgsl")
            .replace("\r\n", "\n")
            .replace(
                "@group(0) @binding(0)\nvar<uniform> scene",
                "var<private> scene",
            ),
        &include_str!("../../../shaders/cloud_field.wgsl").replace(
            "fn authored_cloud_density(horizontal:vec2<f32>,height:f32)->f32 {return -1.0;}",
            include_str!("../../../cloud_volume/formation.wgsl"),
        ),
        include_str!("../../../cloud_volume/sun_grid.wgsl"),
        include_str!("../../../cloud_volume/sun_write.wgsl"),
        &read,
        r#"
@group(0) @binding(2) var<storage,read_write> results:array<vec4<f32>>;
@compute @workgroup_size(32) fn probe(@builtin(global_invocation_id) id:vec3<u32>){
    // 两组线程使用完全相同的指令与输入，仅开关第 6 位。避免拿两个不同内联位置的
    // 浮点消光结果作逐位判据。另留独立积分，继续检查透射率误差。
    let i=id.x%4096u;
    let enabled=id.x<4096u;
    let phase=f32(i/256u);
    let light=normalize(vec3<f32>(0.43,0.24+phase*0.04,-0.6));
    scene.camera_position=vec4<f32>(-1827.55,69.61,-479.77,0.);
    scene.cloud_layer=vec4<f32>(850.,420.,0.6+0.4*f32(i%2u),0.9);
    scene.cloud_wind=vec4<f32>(0.,0.,-307195.+phase*1271.75,11521.-phase*293.5);
    scene.sky_sun=vec4<f32>(light,0.94);
    scene.sky_moon.w=10.;
    scene.directional_direction=DirectionalVector(-light,1u);
    scene.light_counts.w=select(16u,80u,enabled);
    let offset=vec2<f32>(f32(i%16u)-7.5,f32(i/16u%16u)-7.5)*2.325;
    var p=scene.camera_position.xyz+vec3<f32>(offset.x,0.,offset.y)+light*f32(i%37u);
    if i%16u==0u {p.y=965.;}
    if i%16u==1u {p.x+=256.;}
    if i%16u==2u {p.y=-51000.;}
    let lo=max(0.,(scene.cloud_layer.x-p.y)/light.y);
    let hi=min(50000.,(scene.cloud_layer.x+scene.cloud_layer.y-p.y)/light.y);
    let d=sun_grid_lookup(p,light,0u);
    let g=sun_grid_lookup(p,light,1u);
    let reference=cloud_shadow_visibility(p,light);
    let single=sun_beam_midpoint(p,light,lo,hi);
    results[id.x]=vec4<f32>(sun_grid_direct(p,light),sun_grid_bounce(p,light,lo,hi),
        select(vec2<f32>(reference,single),vec2<f32>(d,g),enabled));
}"#,
    ]
    .join("\n");
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(wgsl.into()),
    });
    let program = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("probe"),
        compilation_options: Default::default(),
        cache: None,
    });
    let entries = [(2, &output), (8, &input)].map(|(binding, b)| wgpu::BindGroupEntry {
        binding,
        resource: b.as_entire_binding(),
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &program.get_bind_group_layout(0),
        entries: &entries,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&program);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(COUNT * 2 / 32, 1, 1);
    }
    gpu.queue().submit([encoder.finish()]);
    let values =
        super::super::super::visibility::read_buffer(device, gpu.queue(), &output, 0, size);
    let (grid, reference) = values.split_at(COUNT as usize * 4);
    for channel in 0..2 {
        let mut hits = 0;
        let mut errors = vec![];
        let mut inline_max = 0.0_f32;
        for (i, (row, base)) in grid
            .as_chunks::<4>()
            .0
            .iter()
            .zip(reference.as_chunks::<4>().0.iter())
            .enumerate()
        {
            let value = f32::from_bits(row[channel + 2]);
            let actual = f32::from_bits(row[channel]);
            let original = f32::from_bits(base[channel + 2]);
            let error = (actual - original).abs();
            let bypass = f32::from_bits(base[channel]);
            assert!(
                error < 0.003 && bypass.is_finite(),
                "独立光段偏差 {i} {error}"
            );
            inline_max = inline_max.max((original - bypass).abs());
            if value < 0. {
                assert!(
                    (actual - bypass).abs() < 1e-6,
                    "回退与关闭光场不一致 {i} {actual} {bypass}"
                );
            }
            assert!(error.is_finite() && value.is_finite());
            if i % 16 < 3 {
                assert!(
                    value == -1. && (actual - bypass).abs() < 1e-6,
                    "边界必须回原光段 {i} {value} {error}"
                );
            } else if value >= 0. {
                hits += 1;
                errors.push(error);
            }
        }
        assert!(hits > 2000);
        errors.sort_by(f32::total_cmp);
        let peak = errors[hits - 1];
        let p99 = errors[hits * 99 / 100];
        eprintln!(
            "solar channel={channel} hits={hits} p99={p99} max={peak} inline_max={inline_max}"
        );
        assert!(peak < 0.003 && p99 < 0.001, "光段透射率偏差");
    }
}
