//! VS从原私有Raster BG取400B/selector，经整数FS回读，生产权限保持不变。
use super::*;
const PROBE: &str = r#"
struct CsmProbeOutput { @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) words: vec4<u32>, }
fn csm_probe_words(column: u32) -> vec4<u32> {
    if column < 16u { return bitcast<vec4<u32>>(shadow_csm.light_view_projections[column/4u][column%4u]); }
    if column == 16u { return bitcast<vec4<u32>>(shadow_csm.split_far); }
    if column == 17u { return bitcast<vec4<u32>>(shadow_csm.blend_start); }
    if column < 22u { return bitcast<vec4<u32>>(shadow_csm.bias_texel[column-18u]); }
    if column == 22u { return bitcast<vec4<u32>>(shadow_csm.camera_forward); }
    if column == 23u { return bitcast<vec4<u32>>(shadow_csm.fade); }
    if column == 24u { return shadow_csm.counts; }
    return shadow_selector.counts;
}
@vertex fn csm_probe_vertex(@builtin(vertex_index) vertex: u32,
    @builtin(instance_index) column: u32) -> CsmProbeOutput {
    let corners = array<vec2<f32>,6>(vec2(0.0,0.0),vec2(1.0,0.0),vec2(0.0,1.0),
        vec2(0.0,1.0),vec2(1.0,0.0),vec2(1.0,1.0));
    let uv = corners[vertex];
    return CsmProbeOutput(vec4((f32(column)+uv.x)*2.0/26.0-1.0,uv.y*2.0-1.0,0.0,1.0),csm_probe_words(column));
}
@fragment fn csm_probe_fragment(input: CsmProbeOutput) -> @location(0) vec4<u32> { return input.words; }
"#;
pub(in crate::canvas_wgpu::scene::gpu_tests::cascaded_shadows) fn uniforms(
    renderer: &WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    key: ShadowSliceKey,
    label: &str,
) -> Vec<u32> {
    let device = ctx.device();
    let (group, layout, offsets, leases) = renderer
        .scene
        .pipelines
        .test_shadow_raster_binding(&renderer.scene.shadow_families, key);
    let mut source = crate::canvas_wgpu::scene::pipeline::test_cascade_shader_source(
        renderer.scene.pipelines.storage_instances,
        renderer.scene.pipelines.environment_flavor
            != crate::canvas_wgpu::scene::environment::EnvironmentPipelineFlavor::LegacyModes,
        true,
    );
    source.push_str(PROBE);
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("CSM原Uniform观察"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[None, None, Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("csm_probe_vertex"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("csm_probe_fragment"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba32Uint,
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
    let texture = crate::canvas_wgpu::scene::gpu_tests::target_budget::support::texture(
        device,
        wgpu::TextureFormat::Rgba32Uint,
        [26, 1],
    );
    let view = texture.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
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
        pass.set_bind_group(2, &group, &offsets);
        pass.draw(0..6, 0..26);
    }
    ctx.queue().submit([encoder.finish()]);
    let bytes = crate::canvas_wgpu::scene::gpu_tests::target_budget::support::read(
        &texture,
        16,
        device,
        ctx.queue(),
    );
    let words: Vec<_> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect();
    assert_eq!(words.len(), 104);
    assert_eq!(&words[100..], &[key.cascade_index, 0, 0, 0]);
    crate::canvas_wgpu::scene::gpu_tests::image::save(label, "u32le", &bytes);
    f::json(
        label,
        serde_json::json!({"family_slot":key.family_slot,"cascade_index":key.cascade_index,
        "csm_offsets":offsets,"owners":leases.iter().map(|l|serde_json::json!({"lease":l.id(),"bytes":l.bytes()})).collect::<Vec<_>>(),
        "actual_words":words,"rule":"400B原生产Raster BG VS读取 + 16B真实selector；无COPY_SRC新增"}),
    );
    words[..100].to_vec()
}
