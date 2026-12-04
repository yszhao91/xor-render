//! 借成功mesh/BG/图目录执行有限诊断；原Renderer和所有lease直到同步读回完成。
use super::types::*;
use crate::canvas_wgpu::scene::{environment::EnvironmentPipelineFlavor, SceneRenderer};
use wgpu::util::DeviceExt;

pub(in crate::canvas_wgpu) fn capture(
    scene: &SceneRenderer,
    context: &xor_gpu::GpuContext,
    request: &TerrainMaterialProbeRequest,
) -> Result<TerrainMaterialProbeCapture, String> {
    request.validate()?;
    if scene.targets.is_none() {
        return Err("材质诊断需要已成功准备的实际场景目标".into());
    }
    let (owners, capture_lease) = super::budget::ProbeOwners::reserve(scene, request.quads.len())?;
    let mesh = &scene.mesh;
    let instances = mesh
        .instance_objects
        .iter()
        .enumerate()
        .filter_map(|(i, id)| (id.as_deref() == Some(request.object_id.as_str())).then_some(i))
        .collect::<Vec<_>>();
    let first = *instances.first().ok_or("诊断对象不在成功实例目录")?;
    let batch = mesh
        .batches
        .iter()
        .find(|b| b.instances.contains(&(first as u32)))
        .ok_or("诊断对象没有成功材质batch")?;
    if batch.material_key.normal_key().is_none() {
        return Err("诊断对象没有同源地形细表面绑定".into());
    }
    // 成功Storage提交已释放cold数组；只能从当前持久draw→slot→parameter读取。
    let (slot, parameters) = if scene.pipelines.storage_instances {
        let row = scene
            .instance_buffers
            .probe_material_row(first as u32)
            .ok_or("成功持久表缺少诊断draw")?;
        for draw in &instances {
            let other = scene
                .instance_buffers
                .probe_material_row(*draw as u32)
                .ok_or("成功持久表缺少对象draw")?;
            if other.0 != row.0 {
                return Err("诊断对象具有多个实际材质槽，必须细分来源".into());
            }
        }
        row
    } else {
        let parameters = scene
            .materials
            .as_ref()
            .and_then(|m| m.probe_uniform_parameters(&batch.material_key))
            .ok_or("成功Attributes绑定缺少真实uniform参数")?;
        (0, parameters)
    };
    let programs = mesh
        .author_programs
        .as_ref()
        .ok_or("成功mesh没有作者程序")?;
    let cpu_selector = parameters.optics[2];
    let digest = batch
        .material_key
        .program_digest()
        .ok_or("诊断对象没有作者程序摘要")?;
    let program = programs
        .directory
        .get(&digest)
        .ok_or("诊断程序不在成功目录")?;
    if cpu_selector != 1.0 {
        return Err("诊断作者局部presence必须为1".into());
    }
    let pipelines = &scene.pipelines;
    let source = super::super::material_programs::material_probe_shader(
        program,
        pipelines.storage_instances,
        super::super::pipeline::shader_source_with_material_quality(
            pipelines.storage_instances,
            pipelines.environment_flavor != EnvironmentPipelineFlavor::LegacyModes,
            pipelines.shadow_cascades,
            pipelines.material_quality,
        ),
    )?;
    let material = scene
        .materials
        .as_ref()
        .ok_or("成功scene没有材质GPU owner")?
        .probe_binding(&batch.material_key)
        .ok_or("成功batch没有真实GPU绑定")?;
    let device = context.device();
    let mut input = Vec::<u32>::with_capacity(4 + 32 * 8);
    input.extend([slot, request.quads.len() as u32, 0, 0]);
    for quad in &request.quads {
        for corner in 0..4 {
            let p = quad.world_positions[corner];
            let uv = quad.uvs[corner];
            input.extend([p[0], p[1], p[2], 0., uv[0], uv[1], 0., 0.].map(f32::to_bits));
        }
    }
    input.resize(4 + 32 * 8, 0);
    let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("有界实际quad输入"),
        contents: bytemuck::cast_slice(&input),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let probe_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            count: None,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
        }],
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &probe_layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    });
    let empty_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[],
    });
    let empty = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &empty_layout,
        entries: &[],
    });
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("同ProgramShaderPatch只读诊断"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[
            Some(&empty_layout),
            Some(&pipelines.material_layout),
            Some(&empty_layout),
            Some(&probe_layout),
        ],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("独立只读材质探针"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_material_probe"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_material_probe"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba32Float,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    if let Some(error) = pollster::block_on(validation.pop()) {
        return Err(error.to_string());
    }
    let height = request.quads.len() as u32 * 2;
    let output = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("11通道×2×2有界RGBA32F"),
        size: wgpu::Extent3d {
            width: 22,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = output.create_view(&Default::default());
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("有界材质读回"),
        size: u64::from(height) * 512,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("只读同绑定重求值"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &empty, &[]);
        pass.set_bind_group(1, &material.bind_group, &[]);
        pass.set_bind_group(2, &empty, &[]);
        pass.set_bind_group(3, &group, &[]);
        pass.draw(0..6, 0..1);
    }
    encoder.copy_texture_to_buffer(
        output.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(512),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width: 22,
            height,
            depth_or_array_layers: 1,
        },
    );
    let (tx, rx) = std::sync::mpsc::channel();
    encoder.map_buffer_on_submit(&readback, wgpu::MapMode::Read, .., move |result| {
        let _ = tx.send(result);
    });
    // 即使poll超时/设备失败，已提交命令仍保有源BG和所有收费owner到真实完成。
    let gpu_owners = owners.clone();
    encoder.on_submitted_work_done(move || drop((material, gpu_owners)));
    let submission = context.queue().submit([encoder.finish()]);
    device
        .poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(std::time::Duration::from_secs(30)),
        })
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let mapped = readback.slice(..).get_mapped_range();
    let mut quads = Vec::with_capacity(request.quads.len());
    for (q, request_quad) in request.quads.iter().enumerate() {
        let mut pixels = [[[0.; 4]; 11]; 4];
        for (corner, pixel) in pixels.iter_mut().enumerate() {
            for (channel, value) in pixel.iter_mut().enumerate() {
                for (axis, component) in value.iter_mut().enumerate() {
                    let offset =
                        (q * 2 + corner / 2) * 512 + (channel * 2 + corner % 2) * 16 + axis * 4;
                    *component = f32::from_le_bytes(mapped[offset..offset + 4].try_into().unwrap());
                }
            }
        }
        quads.push(TerrainMaterialProbeQuadCapture {
            screen_origin: request_quad.screen_origin,
            pixels,
        });
    }
    drop(mapped);
    readback.unmap();
    Ok(TerrainMaterialProbeCapture {
        object_id: request.object_id.clone(),
        material_slot: slot,
        cpu_selector,
        graph_directory_digest: programs.directory.digest(),
        quads,
        _capture_lease: capture_lease,
        evidence_scope:
            "原成功BG/图目录的只读GPU重求值；不能当作原Main fragment selector/connected执行见证",
    })
}
