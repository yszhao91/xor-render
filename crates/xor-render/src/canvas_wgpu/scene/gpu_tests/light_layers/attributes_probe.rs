//! 原Attrs VERTEX Buffer的整行GPU观测；生产14属性不改，测试15属性读取zw。
use super::*;
use crate::canvas_wgpu::scene::mesh::{SceneInstance, SceneVertex};
use wgpu::util::DeviceExt;

pub(super) fn words(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) -> Vec<u32> {
    let device = context.device();
    let instances = &renderer.scene.instance_buffers;
    let buffer = instances.attribute_buffer().unwrap();
    assert!(buffer.usage().contains(wgpu::BufferUsages::VERTEX));
    assert_eq!(instances.used_bytes() % 144, 0);
    let rows = u32::try_from(instances.used_bytes() / 144).unwrap();
    assert!(rows > 0 && u64::from(rows) * 144 <= buffer.size());
    assert!(device.limits().max_vertex_attributes >= 15);
    let source = format!(
        "{}\n{}",
        crate::canvas_wgpu::scene::pipeline::shader_source(false),
        include_str!("attributes_probe.wgsl")
    );
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("E51 original Attributes144 fetch observer"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let mut attributes = SceneInstance::ATTRIBUTES.to_vec();
    attributes.push(wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Uint32x2,
        offset: 136,
        shader_location: 14,
    });
    let vertex_layouts = [
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<SceneVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &SceneVertex::ATTRIBUTES,
        },
        wgpu::VertexBufferLayout {
            array_stride: 144,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &attributes,
        },
    ];
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[],
        immediate_size: 0,
    });
    let format = wgpu::TextureFormat::Rgba32Uint;
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("E51 probe15 attributes; production14 unchanged"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("e51_attributes"),
            buffers: &vertex_layouts,
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("e51_attribute_words"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    // 几何输入是观察三角的固定0种子；实例读取始终绑定生产原Buffer与原owner。
    let vertex = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Attributes observer dummy geometry"),
        contents: &[0u8; 3 * std::mem::size_of::<SceneVertex>()],
        usage: wgpu::BufferUsages::VERTEX,
    });
    let texture = super::super::target_budget::support::texture(device, format, [9, rows]);
    let view = texture.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("actual original144B fetch"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                depth_slice: None,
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
        pass.set_vertex_buffer(0, vertex.slice(..));
        pass.set_vertex_buffer(1, buffer.slice(..));
        for row in 0..rows {
            pass.set_viewport(0.0, row as f32, 9.0, 1.0, 0.0, 1.0);
            pass.draw(0..3, row..row + 1);
        }
    }
    context.queue().submit([encoder.finish()]);
    // renderer持续持实际Buffer+原lease到独立观测提交和回读完成，不克隆裸资源。
    let raw = super::super::target_budget::support::read(&texture, 16, device, context.queue());
    let words: Vec<_> = raw
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect();
    assert_eq!(words.len(), rows as usize * 36);
    super::super::image::save(label, "u32le", &raw);
    super::super::image::save(label,"json",&serde_json::to_vec_pretty(&serde_json::json!({"actual_rows":rows,"actual_bytes":raw.len(),"actual_buffer_capacity_bytes":buffer.size(),"actual_lease_id":instances.attribute_lease().unwrap().id(),"production_attributes":SceneVertex::ATTRIBUTES.len()+SceneInstance::ATTRIBUTES.len(),"probe_attributes":SceneVertex::ATTRIBUTES.len()+attributes.len(),"probe_interstage_locations":9,"integer_layers":"u32 fetch; never float", "float_payload":"bitcast preserves original first128B", "scope":"all active complete144B rows; unused capacity tail is not an object record"})).unwrap());
    words
}
