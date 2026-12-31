//! 实际共同帧验证：同签名命中，变更候选取消后仍必须重绘。
use super::{fixture as f, *};
use crate::canvas_wgpu::scene::gpu_tests::runtime_support;
use crate::canvas_wgpu::scene::gpu_tests::target_budget::support;
use crate::canvas_wgpu::WgpuCanvasAttachments;
use std::sync::Arc;
use xor_gpu::GpuContext;

fn render_frame(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
) -> f::Capture {
    let texture = support::texture(context.device(), runtime_support::FORMAT, f::EXTENT);
    let view = texture.create_view(&Default::default());
    let attachments = WgpuCanvasAttachments {
        color_view: &view,
        resolve_target: None,
        format: runtime_support::FORMAT,
        width: f::EXTENT[0],
        height: f::EXTENT[1],
        sample_count: 1,
    };
    let mut frame = context.create_frame_encoder(Some("SHA-04 cache tracked frame"));
    renderer
        .render_frame(&mut frame, attachments, requests)
        .unwrap();
    context.submit_frame(frame.finish()).unwrap();
    f::Capture {
        output: support::read(&texture, 4, context.device(), context.queue()),
        hdr: Vec::new(),
    }
}

#[test]
#[ignore = "真实GPU：静态缓存命中、Caster修订与共同帧取消不发布"]
fn static_shadow_cache_hits_and_cancelled_revision_is_not_published() {
    let context = f::context(true);
    let (scene, assets) = f::scene();
    let requests = f::requests(&scene);
    let mut renderer = f::renderer(
        &context,
        &scene,
        &assets,
        f::config(DirectionalShadowMode::Cascades2, false),
    );

    let cold = render_frame(&mut renderer, &context, &requests);
    let owner = renderer.scene.shadow_cache_owner();
    let (published, _, cold_stats) = owner.snapshot();
    assert!(published.is_empty(), "初始Alpha纹理更新帧不能发布缓存");
    assert_eq!(
        cold_stats.unstable_texture_bypasses, 2,
        "两个阴影族都须绕过尚未稳定的Alpha纹理"
    );

    let warmed = render_frame(&mut renderer, &context, &requests);
    f::equal("Alpha纹理提交后的缓存建立帧与冷绘制一致", &cold, &warmed);
    let (published, first_sequence, warm_stats) = owner.snapshot();
    assert_eq!(published.len(), 2, "两个有效view各有一个静态阴影族");
    assert_eq!(warm_stats.misses, 2, "稳定纹理后首帧应绘制两个ShadowMap族");

    let cached = render_frame(&mut renderer, &context, &requests);
    f::equal("静态阴影缓存命中与冷绘制图像一致", &cold, &cached);
    let (published, previous_sequence, stats) = owner.snapshot();
    assert_eq!(published.len(), 2);
    assert_eq!(stats.hits, 2, "同一提交签名应跳过两个ShadowMap族");
    assert!(previous_sequence.unwrap() > first_sequence.unwrap());
    let _no_render = render_frame(&mut renderer, &context, &[]);
    assert_eq!(
        owner.snapshot(),
        (published.clone(), previous_sequence, stats),
        "NoRender提交也不能晋升或清除阴影缓存状态"
    );

    let mut moved = scene.clone();
    moved.objects[1].position[0] += 1.0;
    renderer.replace_scene(moved.clone());
    let texture = context.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("SHA-04取消候选输出"),
        size: wgpu::Extent3d {
            width: f::EXTENT[0],
            height: f::EXTENT[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: runtime_support::FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let mut cancelled = context.create_frame_encoder(Some("SHA-04 cancelled frame"));
    renderer
        .render_frame(
            &mut cancelled,
            WgpuCanvasAttachments {
                color_view: &view,
                resolve_target: None,
                format: runtime_support::FORMAT,
                width: f::EXTENT[0],
                height: f::EXTENT[1],
                sample_count: 1,
            },
            &requests,
        )
        .unwrap();
    drop(cancelled);
    assert_eq!(
        owner.snapshot(),
        (published.clone(), previous_sequence, stats),
        "丢弃共同帧不能把未提交caster修订写成有效缓存"
    );

    let moved_cold = render_frame(&mut renderer, &context, &requests);
    let (after, sequence, stats) = owner.snapshot();
    assert_eq!(after.len(), 2);
    assert!(sequence.unwrap() > previous_sequence.unwrap());
    assert_eq!(stats.misses, 2, "取消后同一修订必须实际重绘而非命中旧候选");
    assert_eq!(stats.hits, 0);
    let mut uncached_reference = f::renderer(
        &context,
        &moved,
        &assets,
        f::config(DirectionalShadowMode::Cascades2, false),
    );
    let reference = render_frame(&mut uncached_reference, &context, &requests);
    f::equal(
        "caster修订重绘与新renderer冷图一致",
        &moved_cold,
        &reference,
    );

    let moved_cached = render_frame(&mut renderer, &context, &requests);
    f::equal(
        "caster修订后的缓存图与冷绘制一致",
        &moved_cold,
        &moved_cached,
    );
    assert_eq!(owner.snapshot().2.hits, 2);
}

#[test]
#[ignore = "真实 GPU：风动局部重绘与相同姿态整层冷绘制逐像素对照"]
fn wind_shadow_scissor_matches_fresh_depth_after_direction_reversal() {
    let context = f::context(false);
    let (mut scene, assets) = f::scene();
    let mut config = f::config(DirectionalShadowMode::Cascades2, true);
    config.gpu_mesh_lod = true;
    scene.objects[1].wind = Some(crate::canvas_scene::CanvasWindParameters {
        enabled: true,
        direction: [1., 0.],
        amplitude: 0.25,
        root_height: -10.,
        bend_height: 1.,
        frequency_hz: 1.,
        phase_radians: 0.,
    });
    let requests = f::requests(&scene);
    let mut renderer = f::renderer(&context, &scene, &assets, config);
    let _ = render_frame(&mut renderer, &context, &requests);
    let _ = render_frame(&mut renderer, &context, &requests);
    // 读取每层实际 Args，检查局部重绘确实在顶点执行前减少了实例。
    let counts = |renderer: &WgpuCanvasRenderer, path: &str, time: f64| {
        let caster = renderer.scene.shadow_casters.as_ref().unwrap();
        let (args, _, bins, _) = caster.test_outputs();
        let label = format!("wind-window-{time}s-{path}-args");
        let words = f::words(&context, args, &label);
        (0..caster.graph_layout().route_count)
            .map(|route| {
                (0..bins)
                    .map(|bin| words[((route * bins * 2 + bin) * 5 + 1) as usize])
                    .sum::<u32>()
            })
            .collect::<Vec<_>>()
    };
    let mut culled = false;
    for t in [0.25, 0.75] {
        renderer.set_simulation_time_seconds(t).unwrap();
        let local = render_frame(&mut renderer, &context, &requests);
        let stats = renderer
            .diagnostics()
            .cpu_pass_timings
            .iter()
            .find(|v| v.pass == crate::production::ProductionPass::ShadowMap)
            .unwrap()
            .work;
        eprintln!("wind scissor at {t}s {stats:?}");
        assert!(
            stats.draw_calls > stats.indexed_draw_calls,
            "必须真的执行深度复位三角"
        );
        let mut fresh = f::renderer(&context, &scene, &assets, config);
        fresh.set_simulation_time_seconds(t).unwrap();
        let full = render_frame(&mut fresh, &context, &requests);
        assert_eq!(local.output, full.output, "局部重绘与冷图不同");
        // 同次验收包含两个时刻和两条路径，证据按来源分开且禁止覆盖。
        let local_counts = counts(&renderer, "local", t);
        let full_counts = counts(&fresh, "full", t);
        for (active, all) in local_counts.into_iter().zip(full_counts) {
            assert!(active <= all, "局部更新不能扩大投影实例集");
            culled |= active < all;
        }
    }
    assert!(culled, "局部更新没有缩减任何一层的实例集");
    let _ = render_frame(&mut renderer, &context, &requests);
    let work = renderer
        .diagnostics()
        .cpu_pass_timings
        .iter()
        .find(|v| v.pass == crate::production::ProductionPass::ShadowCasterSelection)
        .unwrap()
        .work;
    assert_eq!(work.visibility_candidates, 0, "已缓存的层仍在派发筛选");
}

#[test]
#[ignore = "真实 GPU：双视口静态筛选复用、取消和相机层变化"]
fn submitted_visibility_reuses_only_identical_inputs() {
    // Attributes 夹具的存储槽上限为零。这里要求真实生产 MDI 和八个 Storage 槽。
    let context = f::context(false);
    let (scene, assets) = f::scene();
    let mut requests = f::requests(&scene);
    let mut renderer = f::renderer(
        &context,
        &scene,
        &assets,
        f::config(DirectionalShadowMode::Cascades2, true),
    );
    let dispatches = |r: &WgpuCanvasRenderer| {
        r.diagnostics()
            .cpu_pass_timings
            .iter()
            .find(|t| t.pass == crate::production::ProductionPass::GpuVisibility)
            .expect("帧图仍声明主可见性依赖")
            .work
            .compute_dispatches
    };
    let cold = render_frame(&mut renderer, &context, &requests);
    assert!(dispatches(&renderer) > 0);
    let hot = render_frame(&mut renderer, &context, &requests);
    assert_eq!(dispatches(&renderer), 0);
    f::equal("静态复用保持完整双视口", &cold, &hot);

    let old = requests[0].view_camera.unwrap();
    requests[0].view_camera.as_mut().unwrap().camera.cull_mask =
        crate::canvas_scene::CanvasLayerMask::from_bits(1 << 31);
    let texture = support::texture(context.device(), runtime_support::FORMAT, f::EXTENT);
    let view = texture.create_view(&Default::default());
    let mut cancelled = context.create_frame_encoder(Some("cancel visibility"));
    renderer
        .render_frame(
            &mut cancelled,
            WgpuCanvasAttachments {
                color_view: &view,
                resolve_target: None,
                format: runtime_support::FORMAT,
                width: f::EXTENT[0],
                height: f::EXTENT[1],
                sample_count: 1,
            },
            &requests,
        )
        .unwrap();
    assert!(dispatches(&renderer) > 0);
    drop(cancelled);
    let moved = render_frame(&mut renderer, &context, &requests);
    assert!(dispatches(&renderer) > 0);
    assert_ne!(moved.output, cold.output);
    let repeated = render_frame(&mut renderer, &context, &requests);
    assert_eq!(dispatches(&renderer), 0);
    f::equal("提交后才能复用变更的掩码", &moved, &repeated);
    requests[0].view_camera = Some(old);
    let restored = render_frame(&mut renderer, &context, &requests);
    assert!(dispatches(&renderer) > 0);
    f::equal("切回时恢复冷图", &cold, &restored);

    requests[1].view_camera.as_mut().unwrap().camera.position[0] += 1.0;
    let shifted = render_frame(&mut renderer, &context, &requests);
    assert!(dispatches(&renderer) > 0);
    assert_ne!(shifted.output, cold.output);
    let steady = render_frame(&mut renderer, &context, &requests);
    assert_eq!(dispatches(&renderer), 0);
    f::equal("相机停止后可复用新视锥", &shifted, &steady);
}
