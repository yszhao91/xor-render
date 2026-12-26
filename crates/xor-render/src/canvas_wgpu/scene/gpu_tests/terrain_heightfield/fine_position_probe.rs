//! 生产WGSL实际Compute探针，独立细三角重心与任意TRS参照排除双线性假阳性。
use super::*;
use crate::canvas_wgpu::scene::terrain::surface_normals;
use wgpu::util::DeviceExt;
pub(super) fn verify(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    object: &CanvasSceneObject,
    assets: &RenderAssetSnapshot,
) {
    let owner = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_terrain_normal_owner();
    assert_eq!(owner.buffer.size(), surface_normals::SURFACE_UNIFORM_BYTES);
    let cases = [
        [0.005_f32, 0.02, 0., 0.],
        [0.02, 0.1, 0., 0.],
        [0.3, 0.7, 0., 0.],
        [1., 1., 0., 0.],
        [0., 1., 0., 0.],
        [-1., 2., 0., 0.],
        [0.42, 0.33, 0., 0.],
    ];
    let device = context.device();
    let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("细三角UV"),
        contents: bytemuck::cast_slice(&cases),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("细坐标GPU观测"),
        size: cases.len() as u64 * 16,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let source = include_str!("../../terrain/surface_normals/sampling.wgsl").to_owned()
        + r#"
@group(0) @binding(0) var<storage,read> cases:array<vec4<f32>>;
@group(0) @binding(1) var<storage,read_write> results:array<vec4<f32>>;
@compute @workgroup_size(1) fn main(@builtin(global_invocation_id) id:vec3<u32>){
    results[id.x]=vec4<f32>(ag_terrain_frame(cases[id.x].xy,vec3<f32>(91.0,-7.0,53.0),vec3<f32>(0.0,1.0,0.0)).position,1.0);
}"#;
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("生产细表面三角Shader"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let buffers = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[0, 1].map(|binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            count: None,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage {
                    read_only: binding == 0,
                },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
        }),
    });
    let mut entries = surface_normals::layout_entries();
    for entry in &mut entries {
        entry.visibility = wgpu::ShaderStages::COMPUTE;
    }
    let surface = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &entries,
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&buffers), Some(&surface)],
        immediate_size: 0,
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: Some(&layout),
        module: &shader,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let io = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &buffers,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: input.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: output.as_entire_binding(),
            },
        ],
    });
    let fallback = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let fallback = fallback.create_view(&Default::default());
    for (is_fallback, view) in [(false, &owner.texture.view), (true, &fallback)] {
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &surface,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 50,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 51,
                    resource: owner.buffer.as_entire_binding(),
                },
            ],
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &io, &[]);
            pass.set_bind_group(1, &group, &[]);
            pass.dispatch_workgroups(cases.len() as u32, 1, 1);
        }
        context.queue().submit([encoder.finish()]);
        let words = read::words(
            context,
            &output,
            &format!("terrain-fine-position-triangle-probe-fallback-{is_fallback}"),
        );
        let model = crate::canvas_wgpu::object_transform(object);
        let columns = [
            model.x_axis.to_array(),
            model.y_axis.to_array(),
            model.z_axis.to_array(),
            model.w_axis.to_array(),
        ];
        let mesh = &assets.meshes[0];
        let pair = &assets.terrain_grids[0];
        let dimensions = [pair.source().width(), pair.source().height()];
        let mut nonlinear = 0;
        for (case, actual) in cases.iter().zip(words.as_chunks::<4>().0) {
            let uv = [
                f64::from(case[0].clamp(0., 1.)),
                f64::from(case[1].clamp(0., 1.)),
            ];
            let point = [
                uv[0] * f64::from(dimensions[0] - 1),
                uv[1] * f64::from(dimensions[1] - 1),
            ];
            let lo = [
                (point[0].floor() as u32).min(dimensions[0] - 2),
                (point[1].floor() as u32).min(dimensions[1] - 2),
            ];
            let f = [point[0] - f64::from(lo[0]), point[1] - f64::from(lo[1])];
            let h = |x, z| f64::from(mesh.vertices[(z * dimensions[0] + x) as usize].position[1]);
            let [a, b, c, d] = [
                h(lo[0], lo[1]),
                h(lo[0] + 1, lo[1]),
                h(lo[0], lo[1] + 1),
                h(lo[0] + 1, lo[1] + 1),
            ];
            let height = if f[0] + f[1] <= 1. {
                a * (1. - f[0] - f[1]) + b * f[0] + c * f[1]
            } else {
                b * (1. - f[1]) + c * (1. - f[0]) + d * (f[0] + f[1] - 1.)
            };
            let bilinear =
                (a * (1. - f[0]) + b * f[0]) * (1. - f[1]) + (c * (1. - f[0]) + d * f[0]) * f[1];
            nonlinear += usize::from((height - bilinear).abs() > 0.001);
            let local = [
                (uv[0] - 0.5) * f64::from(pair.size()[0]),
                height,
                (uv[1] - 0.5) * f64::from(pair.size()[2]),
                1.,
            ];
            for axis in 0..3 {
                let expected = if is_fallback {
                    [91., -7., 53.][axis]
                } else {
                    (0..4)
                        .map(|c| local[c] * f64::from(columns[c][axis]))
                        .sum::<f64>()
                };
                let got = f64::from(f32::from_bits(actual[axis]));
                assert!(
                    (got - expected).abs() < 0.00003,
                    "细三角/TRS axis{axis} got={got} expected={expected}"
                );
            }
        }
        assert!(
            nonlinear >= 2,
            "必须覆盖两种非共面三角，双线性不能成为相同参照"
        );
    }
}
