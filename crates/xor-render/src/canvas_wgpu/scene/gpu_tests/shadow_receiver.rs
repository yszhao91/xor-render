//! 真实生产接收平面WGSL在GPU上的独立几何参照；不冒称整场景阴影图像通过。

#[test]
#[ignore = "真实GPU接收平面读回，由Root串行执行"]
fn shadow_receiver_gpu_ignores_brdf_normal_and_preserves_front_mirror_and_degenerate() {
    let context = super::shared_surface::fixture::context(false);
    let device = context.device();
    let source = include_str!("../shaders/shadow_receiver.wgsl").to_owned()
        + r#"
@group(0) @binding(0) var<storage,read_write> output:array<vec4<f32>>;
@compute @workgroup_size(1) fn main(){
    let x=vec3<f32>(1.0,0.0,0.0);let z=vec3<f32>(0.0,0.0,1.0);let n=vec3<f32>(0.0,1.0,0.0);
    output[0]=vec4<f32>(shadow_receiver_normal(x,z,n,n,true),1.0);
    output[1]=vec4<f32>(shadow_receiver_normal(x,z,n,x,true),1.0);
    output[2]=vec4<f32>(shadow_receiver_normal(x,z,n,x,false),1.0);
    output[3]=vec4<f32>(shadow_receiver_normal(-x,z,n,x,true),1.0);
    output[4]=vec4<f32>(shadow_receiver_normal(x,x,n,vec3<f32>(0.6,0.8,0.0),true),1.0);
    output[5]=vec4<f32>(shadow_receiver_normal(vec3<f32>(1.0,0.5,0.0),vec3<f32>(0.0,0.25,1.0),n,x,true),1.0);
}"#;
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("生产阴影接收平面独立GPU对照"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::COMPUTE,
            count: None,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: false },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: Some(&pipeline_layout),
        module: &shader,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 6 * 16,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &layout,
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
        pass.dispatch_workgroups(1, 1, 1);
    }
    context.queue().submit([encoder.finish()]);
    let words =
        super::geometry_paging::observation::words(&context, &output, "shadow-receiver-production");
    // 固定平面/镜像/背面以及斜面解析法线，expected不复用被测函数或CPU镜像。
    let slope_length = 1.3125_f32.sqrt();
    let expected = [
        [0., 1., 0.],
        [0., 1., 0.],
        [0., -1., 0.],
        [0., 1., 0.],
        [0.6, 0.8, 0.],
        [-0.5 / slope_length, 1. / slope_length, -0.25 / slope_length],
    ];
    for (actual, reference) in words.as_chunks::<4>().0.iter().zip(expected) {
        for axis in 0..3 {
            assert!((f32::from_bits(actual[axis]) - reference[axis]).abs() < 0.00001);
        }
        assert_eq!(f32::from_bits(actual[3]), 1.);
    }
    assert_eq!(
        &words[..4],
        &words[4..8],
        "BRDF法线变动不能改变实际几何接收平面"
    );
}
