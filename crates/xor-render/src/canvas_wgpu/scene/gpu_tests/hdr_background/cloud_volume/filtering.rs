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
    let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytes,
        usage: wgpu::BufferUsages::STORAGE,
    });
    let coords = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(&SAMPLES),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 48,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let wgsl=[include_str!("../../../shaders/scene_uniform.wgsl"),
        include_str!("../../../cloud_volume/formation.wgsl"),
        "@group(0) @binding(1) var<storage,read> coords:array<vec4<f32>>;
        @group(0) @binding(2) var<storage,read_write> results:array<vec2<f32>>;
        @compute @workgroup_size(1) fn probe(@builtin(global_invocation_id) id:vec3<u32>){results[id.x]=weather_formation_rb(coords[id.x].xyz);}"].join("\n");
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
    let actual = super::super::super::visibility::read_buffer(device, gpu.queue(), &output, 0, 48);
    for (i, uv) in SAMPLES.iter().enumerate() {
        for (axis, expected) in reference(*uv).into_iter().enumerate() {
            let got = f64::from(f32::from_bits(actual[2 * i + axis]));
            assert!(
                (got - expected).abs() < 2e-6,
                "UVW={uv:?} 分量={axis} {got} 与 {expected}"
            );
        }
    }
}
