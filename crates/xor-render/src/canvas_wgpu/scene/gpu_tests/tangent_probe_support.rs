//! 诊断Fragment回读生产VS与surface_normal的浮点输出，不用Tonemap掩盖方向误差。
use super::super::pipeline;
use super::*;

pub(super) fn normals(
    renderer: &WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<[f32; 4]> {
    values(
        renderer,
        device,
        queue,
        "surface_normal(input, load_material(input), front, slot_gradient(uv_dx, 1u), slot_gradient(uv_dy, 1u), dpdx(input.world_position), dpdy(input.world_position))",
    )
}

// 调用生产VS及指定的生产方向函数，独立32F附件保持浮点误差可见。
pub(super) fn values(
    renderer: &WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    expression: &str,
) -> Vec<[f32; 4]> {
    let scene = &renderer.scene;
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("production TBN float probe"),
        source: wgpu::ShaderSource::Wgsl((pipeline::shader_source(scene.pipelines.storage_instances)
            + &format!("\n@fragment fn fs_normal_probe(input: SceneOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {{ let uv_dx = dpdx(input.uv); let uv_dy = dpdy(input.uv); return vec4<f32>({expression}, 1.0); }}\n")).into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("production TBN probe layout"),
        bind_group_layouts: &[
            Some(&scene.pipelines.uniform_layout),
            Some(&scene.pipelines.material_layout),
            Some(&scene.pipelines.lighting_layout),
        ],
        immediate_size: 0,
    });
    let batch = &scene.mesh.batches[0];
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("production TBN probe pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_scene"),
            compilation_options: Default::default(),
            buffers: &pipeline::passes::vertex_buffers(device),
        },
        primitive: pipeline::raster::primitive(batch.double_sided, batch.mirrored),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_normal_probe"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba32Float,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("TBN Rgba32Float readback"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    // 观察用句柄与真实票据一起保留，直到下方实际GPU回读完成。
    let geometry_pages = scene.geometry_pages.test_pages();
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("TBN float diagnostic pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, scene.uniform_bind_group.gpu(), &[0]);
        pass.set_bind_group(
            1,
            scene
                .materials
                .as_ref()
                .unwrap()
                .bind_group(&batch.material_key),
            &[],
        );
        pass.set_bind_group(2, scene.lighting_bindings_for_view(0), &[]);
        if let Some(buffer) = scene.instance_buffers.attribute_buffer() {
            pass.set_vertex_buffer(1, buffer.slice(..));
        }
        for bin in scene.mesh.base_fragments[0].clone() {
            let geometry = &scene.mesh.base_bins[bin as usize].geometry;
            let page = &geometry_pages[geometry.page.0 as usize];
            pass.set_vertex_buffer(0, page[0].0.slice(..));
            pass.set_index_buffer(page[1].0.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(geometry.triangles.clone(), 0, batch.instances.clone());
        }
    }
    queue.submit([encoder.finish()]);
    super::image::bytes(&texture, device, queue, 16)
        .as_chunks::<16>()
        .0
        .iter()
        .map(|pixel| {
            std::array::from_fn(|axis| {
                f32::from_le_bytes(pixel[axis * 4..axis * 4 + 4].try_into().unwrap())
            })
        })
        .collect()
}
