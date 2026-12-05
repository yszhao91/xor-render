//! actual RGBA16F all-mip Copy原件与208B真实BG uint读取；每rawTexture携原收费凭证。
use super::*;
use crate::canvas_wgpu::scene::environment::EnvironmentPipelineFlavor;
pub(super) fn pair(
    actual: &WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    assets: &RenderAssetSnapshot,
    label: &str,
) {
    let cache = actual.scene.materials.as_ref().unwrap();
    let planes = cache
        .test_normal_moment_planes(Some("revision-image"))
        .unwrap();
    let source = &assets.normal_statistics[0].chain;
    let descriptor = &cache.normal_statistics_graph_layout()[0];
    assert_eq!(
        (
            descriptor.extent,
            descriptor.first_source_mip,
            descriptor.mip_count
        ),
        ([2, 2], 1, 2)
    );
    assert_eq!(cache.resident_stats().resource_count, 9);
    for (plane, (texture, lease)) in planes.iter().enumerate() {
        assert_eq!(texture.format(), wgpu::TextureFormat::Rgba16Float);
        assert_eq!(
            (
                texture.width(),
                texture.height(),
                texture.mip_level_count(),
                lease.bytes()
            ),
            (2, 2, 2, 40)
        );
        for (level, mip) in source.mips[1..].iter().enumerate() {
            let raw = read_mip(ctx, texture, level as u32);
            let author = if plane == 0 {
                &mip.mean_qxx
            } else {
                &mip.qyy_cross
            };
            assert_eq!(
                raw.as_slice(),
                author.as_ref(),
                "实际同尾plane{plane}/mip{level}"
            );
            super::super::super::image::save(
                &format!("{label}-plane{plane}-mip{level}"),
                "rgba16f",
                &raw,
            );
            for value in raw.as_chunks::<2>().0 {
                assert!(half::f16::from_le_bytes(*value).is_finite());
            }
        }
    }
    let bank = cache.test_normal_moment_planes(None).unwrap();
    assert_eq!(bank.iter().map(|(_, lease)| lease.bytes()).sum::<u64>(), 16);
    assert!(planes
        .iter()
        .all(|(_, l)| bank.iter().all(|(_, b)| !l.same_allocation(b))));
    f::json(
        label,
        serde_json::json!({"author_revision":assets.textures[0].revision,"first_source_mip":1,
        "plane_bytes":40,"pair_bytes":80,"absent_bank_bytes":16,"current_resident_bytes":cache.resident_stats().current_capacity_bytes}),
    );
}
fn read_mip(ctx: &Arc<GpuContext>, texture: &wgpu::Texture, level: u32) -> Vec<u8> {
    let [w, h] = [
        (texture.width() >> level).max(1),
        (texture.height() >> level).max(1),
    ];
    let row = w * 8;
    let stride = row.div_ceil(256) * 256;
    let buffer = ctx.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("actual statistical plane mip readback"),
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
    rx.recv_timeout(Duration::from_secs(30)).unwrap().unwrap();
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
    let source = super::super::super::super::pipeline::shader_source_with_material_statistics(
        scene.pipelines.storage_instances,
        scene.pipelines.environment_flavor == EnvironmentPipelineFlavor::FullBindings,
        scene.pipelines.shadow_cascades,
        true,
    ) + r#"
@fragment fn e72_actual_stats_words()->@location(0) vec4<u32> {
 return vec4<u32>(material_sampling.stats_flags,material_sampling.stats_pad,bitcast<vec2<u32>>(material_sampling.emissive_scale));
}"#;
    let shader = ctx
        .device()
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("actual208B statistical uint observer"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
    let layout = ctx
        .device()
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[
                Some(&scene.pipelines.uniform_layout),
                Some(&scene.pipelines.material_layout),
                Some(&scene.pipelines.lighting_layout),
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
                entry_point: Some("vs_sky"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("e72_actual_stats_words"),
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
        pass.set_bind_group(2, scene.lighting_bindings_for_view(0), &[]);
        pass.draw(0..3, 0..1);
    }
    ctx.queue().submit([encoder.finish()]);
    let raw =
        super::super::super::target_budget::support::read(&texture, 16, ctx.device(), ctx.queue());
    super::super::super::image::save(label, "u32le", &raw);
    std::array::from_fn(|i| u32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap()))
}
