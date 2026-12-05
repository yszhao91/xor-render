//! 真实作者尾逐层Copy与实际208B Uniform读取；探针只读绑定，不复制生产采样算法。
use super::*;
pub(super) fn tail(
    actual: &WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    assets: &RenderAssetSnapshot,
    label: &str,
) {
    let cache = actual.scene.materials.as_ref().unwrap();
    assert_eq!(
        actual.scene.pipelines.material_quality,
        SpecularAaMode::TextureFootprint,
        "真实程序族必须是新采样域的原12项"
    );
    assert!(!cache.normal_statistics_enabled());
    assert!(cache
        .test_normal_moment_planes(Some("revision-image"))
        .is_none());
    assert!(
        cache.test_normal_moment_planes(None).is_none(),
        "也不得创建中性bank"
    );
    assert_eq!(
        (
            cache.resident_stats().resource_count,
            cache.resident_stats().current_capacity_bytes
        ),
        (5, 288)
    );
    let graph = &actual.scene.material_graph_layout;
    assert!(graph.normal_statistics.is_empty() && !graph.normal_statistics_bank);
    assert!(graph.sampling.iter().all(|row| row[10..12] == [0, 0]));
    assert_eq!(graph.textures, *cache.texture_graph_layout());
    let descriptor = &graph.textures[0];
    assert_eq!(
        (
            descriptor.extent,
            descriptor.first_source_mip,
            descriptor.mip_count
        ),
        ([2, 2], 1, 2)
    );
    assert_eq!(descriptor.logical_bytes(), Some(20));
    let (texture, lease) = cache.test_asset_texture_with_resource("revision-image");
    assert_eq!(
        (
            texture.format(),
            texture.width(),
            texture.height(),
            texture.mip_level_count(),
            lease.bytes()
        ),
        (wgpu::TextureFormat::Rgba8Unorm, 2, 2, 2, 20)
    );
    for (level, mip) in assets.textures[0].mips[1..].iter().enumerate() {
        let raw = read_mip(ctx, &texture, level as u32);
        assert_eq!(raw.as_slice(), mip.rgba8.as_ref(), "作者尾的实际mip{level}");
        super::super::super::image::save(&format!("{label}-mip{level}"), "rgba8", &raw);
    }
    f::json(
        label,
        serde_json::json!({"mode":"TextureFootprint","author_revision":assets.textures[0].revision,
        "first_source_mip":1,"physical_extent":[2,2],"physical_mips":2,"author_tail_bytes":20,
        "current_bytes":288,"statistics_planes":0,"statistics_bank_bytes":0,"statistics_graph_reads":0}),
    );
}

fn read_mip(ctx: &Arc<GpuContext>, texture: &wgpu::Texture, level: u32) -> Vec<u8> {
    let w = (texture.width() >> level).max(1);
    let h = (texture.height() >> level).max(1);
    let row = w * 4;
    let stride = row.div_ceil(256) * 256;
    let buffer = ctx.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("actual author tail mip readback"),
        size: u64::from(stride) * u64::from(h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = ctx.device().create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: level,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: Some(h),
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    let (tx, rx) = std::sync::mpsc::channel();
    encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |v| {
        tx.send(v).unwrap();
    });
    ctx.queue().submit([encoder.finish()]);
    super::super::super::target_budget::support::wait(ctx.device());
    rx.recv_timeout(std::time::Duration::from_secs(30))
        .unwrap()
        .unwrap();
    let raw = buffer
        .slice(..)
        .get_mapped_range()
        .chunks(stride as usize)
        .flat_map(|r| r[..row as usize].iter().copied())
        .collect();
    buffer.unmap();
    raw
}

pub(super) fn words(
    actual: &WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    group: Option<&wgpu::BindGroup>,
    label: &str,
) -> [u32; 4] {
    let scene = &actual.scene;
    // 读取生产BG的同一个208B buffer，不以CPU签名代替实际GPU值；不需要统计binding12/13。
    let source = r#"
struct ActualSamplingWords { words: array<vec4<u32>, 13>, }
@group(1) @binding(7) var<uniform> actual_sampling: ActualSamplingWords;
@vertex fn probe_vertex(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32> {
 let p=array<vec2<f32>,3>(vec2<f32>(-1.,-1.),vec2<f32>(3.,-1.),vec2<f32>(-1.,3.));
 return vec4<f32>(p[i],0.,1.);
}
@fragment fn probe_words()->@location(0) vec4<u32> {
 return vec4<u32>(actual_sampling.words[2].zw,actual_sampling.words[0].zw);
}"#;
    let shader = ctx
        .device()
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("actual12-entry sampling words observer"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
    let layout = ctx
        .device()
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[
                Some(&scene.pipelines.uniform_layout),
                Some(&scene.pipelines.material_layout),
            ],
            immediate_size: 0,
        });
    let format = wgpu::TextureFormat::Rgba32Uint;
    let pipeline = ctx
        .device()
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("probe_vertex"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("probe_words"),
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
    let texture =
        super::super::super::target_budget::support::texture(ctx.device(), format, [1, 1]);
    let view = texture.create_view(&Default::default());
    let mut encoder = ctx.device().create_command_encoder(&Default::default());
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
        pass.set_bind_group(
            0,
            scene.uniform_bind_group.gpu(),
            &[scene.view_uniforms.offset(0)],
        );
        pass.set_bind_group(
            1,
            group.unwrap_or_else(|| {
                scene
                    .materials
                    .as_ref()
                    .unwrap()
                    .bind_group(&scene.mesh.batches[0].material_key)
            }),
            &[],
        );
        pass.draw(0..3, 0..1);
    }
    ctx.queue().submit([encoder.finish()]);
    let raw =
        super::super::super::target_budget::support::read(&texture, 16, ctx.device(), ctx.queue());
    super::super::super::image::save(label, "u32le", &raw);
    std::array::from_fn(|i| u32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap()))
}
