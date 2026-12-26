use super::*;
use wgpu::util::DeviceExt;
const SAMPLES: [[f32; 4]; 6] = [
    [0.5 / 32., 1.5 / 32., 31.5 / 32., 0.],
    [-0.003, 0.993, 1.003, 0.],
    [0.997, -0.004, 0.991, 0.],
    [0.38, 0.27, 7.5 / 32., 0.],
    [0.45, 0.99, 8.0 / 32., 0.],
    [-9.12, 4.25, 0.77, 0.],
];
fn author(x: u32, y: u32, z: u32) -> [u8; 4] {
    [
        (x * 13 + y * 31 + z * 53) as u8,
        177,
        (x * 57 + y * 19 + z * 11 + 7) as u8,
        19,
    ]
}
fn reference(uv: [f32; 4]) -> [f64; 2] {
    let p: [f64; 3] = std::array::from_fn(|i| f64::from(uv[i]).rem_euclid(1.) * 32. - 0.5);
    let mut out = [0.; 2];
    for j in 0..8 {
        let mut weight = 1.;
        let ijk: [u32; 3] = std::array::from_fn(|axis| {
            let side = (j >> axis) & 1;
            let fract = p[axis] - p[axis].floor();
            weight *= if side == 0 { 1. - fract } else { fract };
            (p[axis].floor() as i32 + side).rem_euclid(32) as u32
        });
        let rgba = author(ijk[0], ijk[1], ijk[2]);
        out[0] += weight * f64::from(rgba[0]) / 255.;
        out[1] += weight * f64::from(rgba[2]) / 255.;
    }
    out
}
#[test]
#[ignore = "真实GPU：验证紧排32³线性体跨切片、三轴重复和带符号UVW的精确插值"]
fn gpu_cloud_trilinear_matches_independent_periodic_xyz_oracle() {
    let gpu = super::super::super::scene_msaa::fixture::context();
    let device = gpu.device();
    let bank = assets(1, author);
    let bytes = &bank.textures[0].mips[0].rgba8;
    // 走生产重排，参考值仍独立从作者逐角计算。
    let mut pairs = vec![0; bytes.len()];
    crate::canvas_wgpu::scene::cloud_volume::packing::write_pairs(bytes, |offset, row| {
        pairs[offset..offset + row.len()].copy_from_slice(row)
    });
    let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: &pairs,
        usage: wgpu::BufferUsages::STORAGE,
    });
    let coords = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(&SAMPLES),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 192,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    // 对同一位置独立逐角求和，覆盖负格坐标、255→0 和跨图册行的 7→8 回绕。
    let field = include_str!("../../../shaders/cloud_field.wgsl");
    let wgsl = [
        include_str!("../../../shaders/scene_uniform.wgsl"),
        &field.replace(
            "fn authored_cloud_density(horizontal:vec2<f32>,height:f32)->f32 {return -1.0;}",
            include_str!("../../../cloud_volume/formation.wgsl"),
        ),
        "@group(0) @binding(1) var<storage,read> coords:array<vec4<f32>>;
        @group(0) @binding(2) var<storage,read_write> results:array<vec4<f32>>;
        @compute @workgroup_size(1) fn probe(@builtin(global_invocation_id) id:vec3<u32>){
            let uv=coords[id.x].xyz;
            let p=uv*256.0-0.375;
            let u=smoothstep(vec3<f32>(0.0),vec3<f32>(1.0),fract(p));
            var expected=0.0;
            for(var k=0u;k<8u;k++){
                let corner=vec3<u32>(k,k>>1u,k>>2u) & vec3<u32>(1u);
                let w=select(vec3<f32>(1.0)-u,u,corner!=vec3<u32>(0u));
                expected+=w.x*w.y*w.z*weather_hash(vec3<i32>(floor(p))+vec3<i32>(corner));
            }
            results[id.x]=vec4<f32>(weather_formation_rb(uv),cloud_noise(p),expected);
            // 同一格内的另一雨幕采样点必须可复用散列值，不能复用插值权重。
            let shifted=floor(p)+0.75*(1.0-fract(p));
            results[6u+id.x]=vec4<f32>(ground_noise(p.xz),cloud_noise(vec3<f32>(p.x,0.0,p.z)),
                cloud_in_cell(cloud_cell(p),shifted),cloud_noise(shifted));
        }",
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
    let entries =
        [(1, &coords), (2, &output), (8, &input)].map(|(binding, b)| wgpu::BindGroupEntry {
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
        pass.dispatch_workgroups(6, 1, 1);
    }
    gpu.queue().submit([encoder.finish()]);
    let actual = super::super::super::visibility::read_buffer(device, gpu.queue(), &output, 0, 192);
    for (i, uv) in SAMPLES.iter().enumerate() {
        let offset = 4 * (SAMPLES.len() + i);
        let ground = f32::from_bits(actual[offset]);
        let plane = f32::from_bits(actual[offset + 1]);
        assert!(
            (ground - plane).abs() < 2e-6,
            "地表截面 {uv:?} {ground} {plane}"
        );
        let shared = f32::from_bits(actual[offset + 2]);
        let full = f32::from_bits(actual[offset + 3]);
        assert!((shared - full).abs() < 2e-6, "雨幕 {uv:?} {shared} {full}");
        let noise = f32::from_bits(actual[4 * i + 2]);
        let reference_noise = f32::from_bits(actual[4 * i + 3]);
        assert!(
            (noise - reference_noise).abs() < 2e-6,
            "格点噪声 {uv:?} {noise} {reference_noise}"
        );
        for (axis, expected) in reference(*uv).into_iter().enumerate() {
            let got = f64::from(f32::from_bits(actual[4 * i + axis]));
            assert!(
                (got - expected).abs() < 2e-6,
                "UVW={uv:?} 分量={axis} {got} 与 {expected}"
            );
        }
    }
}
