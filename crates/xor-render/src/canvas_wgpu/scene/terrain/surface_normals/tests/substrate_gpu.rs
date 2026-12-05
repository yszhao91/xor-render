//! 真设备执行原144B/fine纹理采样及同源基质；CPU不复刻另一张法线银行。
use super::*;
use wgpu::util::DeviceExt;
#[path = "substrate_gpu/bindings.rs"]
mod bindings;
fn shader() -> String {
    format!(
        "{}\n{}\n{}",
        xor_asset::terrain_substrate_shader_library(),
        include_str!("../sampling.wgsl"),
        r#"
struct Probe { uv:vec4<f32>, ranges:vec4<f32>, scale:vec4<f32> }
@group(0) @binding(0) var<storage,read> probes:array<Probe>;
struct Result { position:vec4<f32>, normal:vec4<f32>, weights:vec4<f32> }
@group(0) @binding(1) var<storage,read_write> results:array<Result>;
@compute @workgroup_size(1) fn main(@builtin(global_invocation_id) id:vec3<u32>) {
 if id.x<arrayLength(&probes) {
  let probe=probes[id.x];let uv=probe.uv.xy;
  let p=ag_terrain_material_position(uv,vec3<f32>(0.0));
  let n=ag_terrain_base_normal(uv,vec3<f32>(0.0,1.0,0.0));
  results[id.x].position=vec4<f32>(p,1.0);
  results[id.x].normal=vec4<f32>(n,0.0);
  results[id.x].weights=vec4<f32>(ag_terrain_weights(p,n,probe.ranges.xy,probe.ranges.zw,probe.scale.x),1.0);
 }
}"#
    )
}
#[test]
fn actual_substrate_and_original_fine_frame_wgsl_validate_together() {
    let module = wgpu::naga::front::wgsl::parse_str(&shader()).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
}
#[test]
#[ignore = "实际GPU专项：原fine纹理/144B变换/CPU共享基质读回"]
fn actual_gpu_substrate_matches_cpu_fine_frame_with_general_trs() {
    // 借原测试工厂的唯一后端映射/HighPerformance请求，不复制环境解析或另造runtime。
    let (device, queue) = crate::canvas_wgpu::scene::gpu_tests::runtime_support::device(false);
    let info = device.adapter_info();
    eprintln!("实际共享基质GPU：{info:?}");
    assert_ne!(
        info.device_type,
        wgpu::DeviceType::Cpu,
        "不能以软件adapter冒称真实设备"
    );
    if let Ok(required) = std::env::var("XOR_RENDER_TEST_BACKEND") {
        if ["vulkan", "dx12"].contains(&required.as_str()) {
            assert_eq!(
                format!("{:?}", info.backend).to_lowercase(),
                required,
                "核对原工厂实际选择的后端"
            );
        }
    }
    let (mesh, pair) = grid();
    let size = pair.size();
    let mut object = crate::canvas_scene::CanvasSceneObject::new(
        "substrate",
        crate::canvas_scene::CanvasSceneShape::Plane,
    );
    object.position = [-2380., 178., 2400.];
    object.rotation_degrees = [13., 27., -8.];
    object.scale = [2., 3., 4.];
    let model = crate::canvas_wgpu::object_transform(&object);
    let normal = model.inverse().transpose();
    let probes = (0..=16)
        .flat_map(|x| {
            [0., 0.125, 0.3333, 0.5, 0.875, 1.]
                .into_iter()
                .flat_map(move |z| {
                    [[0.035, 0.16, 125., 235.], [0., 0.9, 1000., 1200.]]
                        .map(|ranges| [[x as f32 / 16., z, 0., 0.], ranges, [140., 0., 0., 0.]])
                })
        })
        .collect::<Vec<_>>();
    let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("substrate-uv"),
        contents: bytemuck::cast_slice(&probes),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let bytes = (probes.len() * 48) as u64;
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("substrate-output"),
        size: bytes,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("substrate-readback"),
        size: bytes,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("original-144B-frame"),
        contents: bytemuck::cast_slice(&transform(&object, size)),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("original-fine-normal-height"),
        size: wgpu::Extent3d {
            width: 17,
            height: 9,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let payload = source::payload(&mesh, [17, 9], 2448).unwrap();
    queue.write_texture(
        texture.as_image_copy(),
        &payload,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(17 * 16),
            rows_per_image: Some(9),
        },
        texture.size(),
    );
    let texture_view = texture.create_view(&Default::default());
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("actual-shared-substrate"),
        source: wgpu::ShaderSource::Wgsl(shader().into()),
    });
    let layouts = bindings::layouts(&device);
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("actual-unfilterable-fine-frame"),
        bind_group_layouts: &[Some(&layouts[0]), Some(&layouts[1])],
        immediate_size: 0,
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("actual-shared-substrate"),
        layout: Some(&pipeline_layout),
        module: &shader,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let group0 = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("substrate-probes"),
        layout: &pipeline.get_bind_group_layout(0),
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
    let group1 = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("original-fine-frame"),
        layout: &pipeline.get_bind_group_layout(1),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 50,
                resource: wgpu::BindingResource::TextureView(&texture_view),
            },
            wgpu::BindGroupEntry {
                binding: 51,
                resource: uniform.as_entire_binding(),
            },
        ],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group0, &[]);
        pass.set_bind_group(1, &group1, &[]);
        pass.dispatch_workgroups(probes.len() as u32, 1, 1);
    }
    encoder.copy_buffer_to_buffer(&output, 0, &readback, 0, bytes);
    let submission = queue.submit([encoder.finish()]);
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    readback.map_async(wgpu::MapMode::Read, .., move |result| {
        let _ = sender.send(result);
    });
    device
        .poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(std::time::Duration::from_secs(10)),
        })
        .unwrap();
    receiver
        .recv_timeout(std::time::Duration::from_secs(10))
        .unwrap()
        .unwrap();
    let data = readback.get_mapped_range(..);
    let values: &[[f32; 12]] = bytemuck::cast_slice(&data);
    let mut unsaturated = 0;
    for (probe, actual) in probes.iter().zip(values) {
        let rule = xor_asset::TerrainSubstrateRuleV1 {
            slope: [probe[1][0], probe[1][1]],
            height: [probe[1][2], probe[1][3]],
            macro_scale: probe[2][0],
        };
        let frame = pair
            .source()
            .material_frame_sample(size, [probe[0][0], probe[0][1]])
            .unwrap()
            .unwrap();
        let v = frame.local_position;
        let p = model * rcmg_game::Vec4::new(v[0], v[1], v[2], 1.);
        let v = frame.smooth_normal_local;
        let n = (normal * rcmg_game::Vec4::new(v[0], v[1], v[2], 0.))
            .truncate()
            .normalize();
        let w = rule
            .automatic_weights([p.x, p.y, p.z], [n.x, n.y, n.z])
            .unwrap();
        for (a, b) in actual[..3].iter().zip([p.x, p.y, p.z]) {
            assert!((a - b).abs() < 0.001, "位置{probe:?}: {actual:?}");
        }
        for (a, b) in actual[4..7].iter().zip([n.x, n.y, n.z]) {
            assert!((a - b).abs() < 0.00001, "法线{probe:?}: {actual:?}");
        }
        for (a, b) in actual[8..11].iter().zip(w) {
            assert!(
                (a - b).abs() < 0.00002,
                "基质{probe:?}: {actual:?} vs {w:?}"
            );
        }
        if actual[10] > 0.001 && actual[10] < 0.999 && actual[8] > 0.001 && actual[9] > 0.001 {
            unsaturated += 1;
        }
    }
    assert!(
        unsaturated >= 10,
        "真样本必须同时覆盖非饱和岩/草/土，不能只用rock=1通过"
    );
    if let Some(directory) = std::env::var_os("XOR_RENDER_EVIDENCE_DIR") {
        let path = std::path::PathBuf::from(directory);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(
            path.join("material-substrate-fine-frame-gpu.json"),
            serde_json::to_vec_pretty(&serde_json::json!({"adapter":format!("{info:?}"),
            "size":size,"surface_transform":transform(&object,size),"probes":probes,"gpu":values,
            "unsaturated_three_layer_samples":unsaturated,"position_tolerance":0.001,
            "normal_tolerance":0.00001,"weights_tolerance":0.00002}))
            .unwrap(),
        )
        .unwrap();
    }
    drop(data);
    readback.unmap();
}
