//! 借用真实生产几何/Scene/BG；配对持有环境与group2凭证直到实际submit/read完成。
use super::*;
use crate::canvas_wgpu::scene::pipeline;

pub(in crate::canvas_wgpu::scene::gpu_tests::environment) struct FragmentInputs {
    pub normal: [f32; 3],
    pub view: [f32; 3],
    pub no_v: f32,
    pub roughness: f32,
    pub uv: [f32; 2],
    pub dfg: [f64; 2],
    pub lod: f32,
    pub metallic: f32,
    pub occlusion: f32,
    pub intensity: f32,
    pub base: [f64; 4],
    pub diffuse: [f64; 4],
    pub prefilter: [f64; 4],
    pub indirect: [f64; 4],
    pub encoded: [f64; 4],
}

/// 固定64²生产帧的(32,32)像素中心；九次单附件分别观测输入、代数和格式转换前值。
pub(in crate::canvas_wgpu::scene::gpu_tests::environment) fn fragment_inputs(
    renderer: &WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
) -> FragmentInputs {
    let scene = &renderer.scene;
    assert_eq!(
        scene.mesh.batches.len(),
        1,
        "F固定单平面，不覆盖多几何深度决议"
    );
    let environment = scene.environment.binding_snapshot().unwrap();
    let (group, group_leases) = scene.test_lighting_binding_resources();
    for lease in [
        &environment.diffuse.lease,
        &environment.prefilter.lease,
        &environment.dfg.lease,
        &environment.params.lease,
    ] {
        assert!(group_leases
            .iter()
            .any(|owner| owner.same_allocation(lease)));
    }
    // 原sampler和DFG均来自此生产group2；没有新建相似sampler或裸Texture clone。
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("F actual production fragment input observer"),
        source: wgpu::ShaderSource::Wgsl(
            (pipeline::shader_source(scene.pipelines.storage_instances)
                + include_str!("fragment_inputs.wgsl"))
            .into(),
        ),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("F原生产Scene/Material/Lighting布局"),
        bind_group_layouts: &[
            Some(&scene.pipelines.uniform_layout),
            Some(&scene.pipelines.material_layout),
            Some(&scene.pipelines.lighting_layout),
        ],
        immediate_size: 0,
    });
    let entries = [
        "fs_f_view",
        "fs_f_normal",
        "fs_f_dfg",
        "fs_f_scalars",
        "fs_f_base",
        "fs_f_diffuse",
        "fs_f_prefilter",
        "fs_f_indirect",
        "fs_f_encoded",
    ];
    let targets: [wgpu::Texture; 9] = std::array::from_fn(|_| {
        support::frame::texture(device, wgpu::TextureFormat::Rgba32Float, [64, 64])
    });
    let views = targets
        .each_ref()
        .map(|texture| texture.create_view(&Default::default()));
    let batch = &scene.mesh.batches[0];
    let pipelines: [wgpu::RenderPipeline; 9] = std::array::from_fn(|index| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("F独立32F输入/硬件过滤观察"),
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
                entry_point: Some(entries[index]),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba32Float,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    });
    // 观察用句柄与真实票据一起保留，直到下方实际GPU回读完成。
    let geometry_pages = scene.geometry_pages.test_pages();
    let mut encoder = device.create_command_encoder(&Default::default());
    for (pipeline, view) in pipelines.iter().zip(&views) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("F actual fragment observation"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 13.0,
                        g: 17.0,
                        b: 19.0,
                        a: 23.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        // 调用者刚提交唯一rect(0,0,64,64)；view_params实际写slot0，而非猜测最新slot。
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
        pass.set_bind_group(2, &group, &[]);
        if let Some(buffer) = scene.instance_buffers.attribute_buffer() {
            pass.set_vertex_buffer(1, buffer.slice(..));
        }
        // vs_scene只消费直接对象表/属性；没有读取group3可见目录。
        for bin in scene.mesh.base_fragments[0].clone() {
            let geometry = &scene.mesh.base_bins[bin as usize].geometry;
            let page = &geometry_pages[geometry.page.0 as usize];
            pass.set_vertex_buffer(0, page[0].0.slice(..));
            pass.set_index_buffer(page[1].0.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(geometry.triangles.clone(), 0, batch.instances.clone());
        }
    }
    queue.submit([encoder.finish()]);
    let pixels: [[f32; 4]; 9] = std::array::from_fn(|index| {
        let bytes = super::super::super::image::bytes(&targets[index], device, queue, 16);
        super::super::super::image::save(&format!("{label}-{}", entries[index]), "rgba32f", &bytes);
        let pixel = &bytes[(32 * 64 + 32) * 16..(32 * 64 + 33) * 16];
        std::array::from_fn(|axis| {
            f32::from_le_bytes(pixel[axis * 4..axis * 4 + 4].try_into().unwrap())
        })
    });
    // 到此实际采样完成；所有配对owner仍在作用域内，退款不由未配票的raw句柄拖延。
    FragmentInputs {
        normal: pixels[1][..3].try_into().unwrap(),
        view: pixels[0][..3].try_into().unwrap(),
        no_v: pixels[1][3],
        roughness: pixels[0][3],
        uv: pixels[2][2..].try_into().unwrap(),
        dfg: [f64::from(pixels[2][0]), f64::from(pixels[2][1])],
        lod: pixels[3][0],
        metallic: pixels[3][1],
        occlusion: pixels[3][2],
        intensity: pixels[3][3],
        base: pixels[4].map(f64::from),
        diffuse: pixels[5].map(f64::from),
        prefilter: pixels[6].map(f64::from),
        indirect: pixels[7].map(f64::from),
        encoded: pixels[8].map(f64::from),
    }
}
