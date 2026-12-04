//! 独立FS读取实际Shadow；保守min缩图检查caster和页等价，不冒充全分辨率质量门。
use super::*;

const SOURCE: &str = r#"
@group(0) @binding(0) var source: texture_depth_2d;
@vertex fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let points = array<vec2<f32>,3>(vec2(-1.0,-1.0),vec2(3.0,-1.0),vec2(-1.0,3.0));
    return vec4(points[index],0.0,1.0);
}
@fragment fn depth(@builtin(position) p: vec4<f32>) -> @location(0) f32 {
    let size = textureDimensions(source);
    let output = vec2<u32>(97u,65u);
    let cell = vec2<u32>(p.xy);
    let first = cell * size / output;
    let end = min(((cell + vec2<u32>(1u)) * size + output - vec2<u32>(1u)) / output,size);
    var closest = 1.0;
    for (var y = first.y; y < end.y; y += 1u) {
        for (var x = first.x; x < end.x; x += 1u) {
            closest = min(closest,textureLoad(source,vec2<i32>(i32(x),i32(y)),0));
        }
    }
    return closest;
}
"#;

pub(super) fn read(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) -> Vec<u32> {
    read_with_coverage(renderer, context, label, true)
}

/// 共享实际深度观测；全隐藏场景允许clear，旧几何合同仍要求真实caster。
pub(in crate::canvas_wgpu::scene::gpu_tests) fn read_with_coverage(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
    require_nonclear: bool,
) -> Vec<u32> {
    read_family_with_coverage(renderer, context, 0, label, require_nonclear)
}

/// 新逐view合同借用同一独立Shader观测，不把旧单图结果移作新族证明。
pub(in crate::canvas_wgpu::scene::gpu_tests) fn read_family_with_coverage(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    slot: u32,
    label: &str,
    require_nonclear: bool,
) -> Vec<u32> {
    let device = context.device();
    let family = renderer.scene.shadow_families.family_for_view(slot);
    let source = family.view;
    let extent = fixture::EXTENT;
    let format = wgpu::TextureFormat::R32Float;
    let target = super::super::target_budget::support::texture(device, format, extent);
    let view = target.create_view(&Default::default());
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("实际Shadow独立观测layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        }],
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("实际Shadow观测group"),
        layout: &layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(source),
        }],
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("实际Shadow独立textureLoad min观测"),
        source: wgpu::ShaderSource::Wgsl(SOURCE.into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Shadow观测pipeline layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("实际Shadow观测pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("depth"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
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
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("实际Shadow min缩图观测"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 2.0,
                        g: 0.0,
                        b: 0.0,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
    context.queue().submit([encoder.finish()]);
    // renderer的真实target owner在整个独立提交及完成回读期间持续存在。
    let raw = super::super::target_budget::support::read(&target, 4, device, context.queue());
    let result: Vec<_> = raw
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect();
    assert!(result.iter().all(
        |&word| f32::from_bits(word).is_finite() && (0.0..=1.0).contains(&f32::from_bits(word))
    ));
    assert!(
        !require_nonclear || result.iter().any(|&word| f32::from_bits(word) < 1.0),
        "Shadow必须包含实际非clear遮挡体"
    );
    super::super::image::save(label, "u32", &raw);
    super::super::image::save(
        label,
        "json",
        &serde_json::to_vec_pretty(&serde_json::json!({
            "view_slot":slot,"allocation_id":family.lease.id(),
            "source_extent":family.resolution,"output_extent":extent,
            "rule":"每output tile覆盖源texel整数区间并textureLoad取min；不是完整Shadow逐样本质量门",
            "nonclear_samples":result.iter().filter(|&&word| f32::from_bits(word)<1.0).count(),
        }))
        .unwrap(),
    );
    result
}
