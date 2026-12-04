//! 只读故障定位：复用实际12项材质BG，保存GPU原RGB，不调用生产法线/粗糙度核。
use super::*;

const SHADER: &str = r#"
@group(1) @binding(2) var actual_normal: texture_2d<f32>;
@group(1) @binding(8) var actual_sampler: sampler;
@vertex fn vs(@builtin(vertex_index) index:u32)->@builtin(position) vec4<f32> {
    let xy=array<vec2<f32>,3>(vec2(-1.,-1.),vec2(3.,-1.),vec2(-1.,3.));
    return vec4(xy[index],0.,1.);
}
@fragment fn fs(@builtin(position) position:vec4<f32>)->@location(0) vec4<f32> {
    let cell=vec2<u32>(position.xy);
    let current_uv=vec2<f32>(13.5/32.,8.5/32.);
    var uv=current_uv;
    var dx=vec2<f32>(1./32.,0.);
    var dy=vec2<f32>(0.,1./32.);
    if cell.x<4u {
        let midpoint=(vec2<f32>(cell)+vec2(.5))*.25-vec2(.5);
        uv+=midpoint/32.;
        dx*=.25;
        dy*=.25;
    }
    return textureSampleGrad(actual_normal,actual_sampler,uv,dx,dy);
}
"#;

pub(super) fn read(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) -> [[f64; 4]; 20] {
    let device = context.device();
    let materials = renderer.scene.materials.as_ref().unwrap();
    // 凭证与BG在真实提交/读回结束前同时保留，不用作者CPU Texture重造绑定。
    let actual = materials.test_bindings_with_resources();
    assert_eq!(actual.len(), 1);
    let empty_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("E73 RGB probe empty group0"),
        entries: &[],
    });
    let empty = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("E73 RGB probe empty group0"),
        layout: &empty_layout,
        entries: &[],
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("E73 actual material RGB probe"),
        bind_group_layouts: &[
            Some(&empty_layout),
            Some(&renderer.scene.pipelines.material_layout),
        ],
        immediate_size: 0,
    });
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("E73 sampled RGB only"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("E73 raw sampled RGB probe"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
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
    let output = super::super::target_budget::support::texture(
        device,
        wgpu::TextureFormat::Rgba32Float,
        [5, 4],
    );
    let view = output.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("E73 sampled RGB observation"));
    {
        let mut pass = frame
            .encoder_mut()
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("E73 sampled RGB observation"),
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
        pass.set_bind_group(1, &actual[0].0, &[]);
        pass.draw(0..3, 0..1);
    }
    let receipt = context.submit_frame(frame.finish()).unwrap();
    let raw = super::super::target_budget::support::read(&output, 16, device, context.queue());
    super::super::image::save(label, "f32", &raw);
    assert_eq!(raw.len(), 5 * 4 * 16);
    let pixels = raw.as_chunks::<16>().0;
    let values: [[f64; 4]; 20] = std::array::from_fn(|p| {
        std::array::from_fn(|i| {
            f64::from(f32::from_le_bytes(
                pixels[p][i * 4..i * 4 + 4].try_into().unwrap(),
            ))
        })
    });
    assert!(values.iter().flatten().all(|v| v.is_finite()));
    json(
        label,
        serde_json::json!({
            "extent":[5,4],"failing_pixel":[13,8],"submission":receipt.sequence(),
            "columns":"0..3 = x midpoint tap, y=0..3; column4 = original center Grad (repeated)",
            "source":"actual MaterialGpuCache BG and paired leases, original normal Texture/Sampler",
            "values":values,"scope":"RGB only; no production normal/filter kernel creates expected N/r"
        }),
    );
    values
}

#[test]
#[ignore = "只读失败定位；Root统一构建执行，不计E73合同通过"]
fn production_normal_footprint_raw_sampling_diagnostic() {
    let payload = data::cook();
    let context = super::super::shared_surface::fixture::context(false);
    let (scene, assets) = data::scene(&payload, true, -2.);
    let mut renderer = fixture::renderer(
        &context,
        &scene,
        &assets,
        SpecularAaMode::TextureFootprint,
        SceneMsaaMode::Disabled,
        false,
    );
    let captured = capture::draw(
        &mut renderer,
        &context,
        &data::request(RenderCanvasProfile::Game),
        "e73-diagnostic-surface",
    );
    let _ = read(&renderer, &context, "e73-failed-point-rgb-taps");
    assert_eq!(captured.extent, EXTENT);
}
