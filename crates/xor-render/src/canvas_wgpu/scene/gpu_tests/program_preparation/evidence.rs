//! 有限实际RGBA/HDR、20B caster命令与Shadow minprobe；不重复旧专项矩阵。
use super::*;
use crate::canvas_wgpu::scene::shadow_cascades::ShadowSliceKey;

pub(super) fn reference(
    ctx: &Arc<GpuContext>,
    source: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    actual: (&WgpuCanvasRenderer, &f::Capture),
    label: &str,
    raw: bool,
) -> f::Capture {
    let mut fixed = fixture::renderer(ctx, source, assets, config, true);
    let expected = f::draw(&mut fixed, ctx, &f::requests(source));
    f::equal(label, actual.1, &expected);
    assert!(actual
        .1
        .hdr
        .as_chunks::<2>()
        .0
        .iter()
        .all(|word| u16::from_le_bytes(*word) & 0x7c00 != 0x7c00));
    assert!(actual.1.hdr.as_chunks::<8>().0.iter().any(|pixel| {
        pixel[..6]
            .as_chunks::<2>()
            .0
            .iter()
            .any(|word| u16::from_le_bytes(*word) & 0x7fff != 0)
    }));
    caster_pair(actual.0, &fixed, ctx, source, label, raw);
    if raw {
        if config.gpu_occlusion_producer {
            m1_pair(actual.0, &fixed, ctx, label);
        }
        let k = config.shadow_cascade_count();
        for cascade_index in [0, k - 1] {
            let key = ShadowSliceKey {
                family_slot: 0,
                cascade_index,
            };
            let a = super::super::cascaded_shadows::observation::depth(
                actual.0,
                ctx,
                key,
                &format!("{label}-actual-depth-{cascade_index}"),
                false,
            );
            let b = super::super::cascaded_shadows::observation::depth(
                &fixed,
                ctx,
                key,
                &format!("{label}-reference-depth-{cascade_index}"),
                false,
            );
            assert_eq!(a, b, "同实际Device同配置Shadow caster深度");
        }
    }
    expected
}

fn m1_pair(
    actual: &WgpuCanvasRenderer,
    reference: &WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    label: &str,
) {
    let read = |renderer: &WgpuCanvasRenderer, suffix: &str| {
        let views = renderer.scene.occlusion.test_views();
        assert!(!views.is_empty());
        let mut all = Vec::new();
        let mut directory = Vec::new();
        for view in views {
            for (mip, &extent) in view.mips.iter().enumerate() {
                let words = super::super::occlusion_producer::readback::texture(
                    ctx.device(),
                    ctx.queue(),
                    &view.hzb.0,
                    mip as u32,
                    extent,
                );
                assert_eq!(words.len(), (extent[0] * extent[1]) as usize);
                assert!(words.iter().all(|&word| {
                    let value = f32::from_bits(word);
                    value.is_finite() && (0.0..=1.0).contains(&value)
                }));
                directory.push(serde_json::json!({"view":view.slot,"mip":mip,"extent":extent,"word_offset":all.len()}));
                all.extend(words);
            }
        }
        super::super::image::save(
            &format!("{label}-{suffix}-m1"),
            "u32le",
            bytemuck::cast_slice(&all),
        );
        f::json(
            &format!("{label}-{suffix}-m1"),
            serde_json::json!({"actual_mips":directory,
            "boundary":"真实M1 producer全部HZB层finite[0,1]/逐字对照；M2遮挡拒绝仍OPEN"}),
        );
        all
    };
    assert_eq!(read(actual, "actual"), read(reference, "reference"));
}

fn caster_pair(
    actual: &WgpuCanvasRenderer,
    reference: &WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    source: &CanvasSceneSnapshot,
    label: &str,
    save: bool,
) {
    let a = caster(actual, ctx, source, &format!("{label}-actual"), save);
    let b = caster(reference, ctx, source, &format!("{label}-reference"), save);
    assert_eq!(
        a, b,
        "同source的完整Args/Visible不受程序准备/Count固定回退影响"
    );
}

fn caster(
    renderer: &WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    source: &CanvasSceneSnapshot,
    label: &str,
    save: bool,
) -> (Vec<u32>, Vec<u32>) {
    let caster = renderer.scene.shadow_casters.as_ref().unwrap();
    let (args, visible, bins, candidates) = caster.test_outputs();
    let read = |buffer: &wgpu::Buffer| {
        super::super::visibility::read_buffer(ctx.device(), ctx.queue(), buffer, 0, buffer.size())
    };
    let args = read(args);
    let visible = read(visible);
    if save {
        super::super::image::save(
            &format!("{label}-args"),
            "u32le",
            bytemuck::cast_slice(&args),
        );
        super::super::image::save(
            &format!("{label}-visible"),
            "u32le",
            bytemuck::cast_slice(&visible),
        );
    }
    let mut total_selected = 0;
    for route in 0..caster.graph_layout().route_count {
        for (bin, physical) in renderer.scene.mesh.base_bins.iter().enumerate() {
            let batch = &renderer.scene.mesh.batches[physical.base_batch as usize];
            for stream in 0..2 {
                let row =
                    &args[((route * bins * 2) as usize + bin + stream * bins as usize) * 5..][..5];
                if stream == 0 {
                    let geometry = &physical.geometry.triangles;
                    assert_eq!(row[0], geometry.end - geometry.start);
                    assert_eq!(row[2], geometry.start);
                } else {
                    // Shadow只绘制三角形；保留的edge参数行必须零几何并共享同一计数。
                    assert_eq!(row[0], 0);
                    assert_eq!(row[2], 0);
                    let triangles = &args[((route * bins * 2) as usize + bin) * 5..][..5];
                    assert_eq!(row[1], triangles[1]);
                }
                assert_eq!(row[3], 0);
                let base = route * candidates + batch.instances.start;
                assert_eq!(
                    row[4],
                    if renderer.scene.indirect_index_mode.global_first_instance() {
                        base
                    } else {
                        0
                    }
                );
                assert!(row[1] <= batch.instances.end - batch.instances.start);
                if stream == 0 {
                    total_selected += row[1];
                    for &index in &visible[base as usize..base as usize + row[1] as usize] {
                        assert!(batch.instances.contains(&index));
                        let id = renderer.scene.mesh.instance_objects[index as usize]
                            .as_ref()
                            .unwrap();
                        let author = source
                            .objects
                            .iter()
                            .find(|object| &object.id == id)
                            .unwrap();
                        assert!(author.renderable && author.cast_shadows);
                        assert!(author.visible || author.shadow_caster_policy == crate::canvas_scene::CanvasShadowCasterPolicy::CastWhenHidden);
                        assert!(author
                            .lighting_layers
                            .intersects(fixture::light(source).shadow_caster_mask));
                        assert_ne!(
                            author.material.inline_surface.alpha_mode,
                            crate::production::RenderAlphaMode::Blend
                        );
                    }
                }
            }
        }
    }
    assert!(total_selected > 0, "实际caster必须产生非零20B命令");
    if save {
        f::json(
            &format!("{label}-facts"),
            serde_json::json!({"diagnostics":renderer.diagnostics(),
            "caster_memory":caster.memory(),"bins":bins,"candidates":candidates,"selected_triangle_instances":total_selected,
            "current_seven_buffers":caster.test_resources().iter().map(|(b,l)|serde_json::json!({"bytes":b.size(),"lease":l.id(),"charged":l.bytes()})).collect::<Vec<_>>(),
            "boundary":"API counters不等同native编译次数；Shadow只第0/末级minprobe；FPS未测"}),
        );
    }
    (args, visible)
}

pub(super) fn draw_timed(
    renderer: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    source: &CanvasSceneSnapshot,
) -> (f::Capture, u64) {
    let started = web_time::Instant::now();
    let pending = f::encode(renderer, ctx, &f::requests(source)).unwrap();
    let cpu_ns = u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX);
    (pending.submit(ctx), cpu_ns)
}
