//! 取生产可见度函数，用单位反向正交投影隔离透射及遮挡边界，深度 0..1 对应 1 m。
#[test]
#[ignore = "实机：间接光跨前景、斜率、中点厚度、短光段"]
fn indirect_visibility_rejects_barriers_and_respects_slope() {
    let gpu = super::super::scene_msaa::fixture::context();
    let device = gpu.device();
    let size = 16;
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });

    let production = include_str!("../../post/temporal_aa/indirect.wgsl");
    let code = production
        .split_once("fn bounce_visibility")
        .unwrap()
        .1
        .split_once("fn bounce(")
        .unwrap()
        .0;
    let wgsl = [
        r#"
@group(0) @binding(2) var<storage,read_write> values:vec4<f32>;
fn bounce_world(p:vec2<i32>,d:f32)->vec3<f32>{return vec3<f32>(vec2<f32>(p),d);}
fn finite(d:f32)->bool{return abs(d)<1e20;}
fn bounce_visibility"#,
        &code.replace("textureLoad(current_depth, mid, 0).x", "0.5"),
        r#"
@compute @workgroup_size(1) fn probe(){
    let p=vec2<i32>(2,2);
    let q=vec2<i32>(6,2);
    values=vec4<f32>(
        bounce_visibility(p,q,0.1,0.2,0.04),
        bounce_visibility(p,q,0.2,0.8,0.04),
        bounce_visibility(p,q,0.44,0.44,0.04),
        bounce_visibility(p,p+vec2<i32>(2,0),0.1,0.1,0.04));
}"#,
    ]
    .concat();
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
    let entries = [(2, &output)].map(|(binding, b)| wgpu::BindGroupEntry {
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
        pass.dispatch_workgroups(1, 1, 1);
    }
    gpu.queue().submit([encoder.finish()]);
    let values = super::super::visibility::read_buffer(device, gpu.queue(), &output, 0, size);

    for (&bits, expected) in values.iter().zip([0., 1., 0.5, 1.]) {
        assert!((f32::from_bits(bits) - expected).abs() < 1e-5);
    }
}
