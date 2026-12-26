//! 固定MDI与原逐bin同输入对照：真正RGBA/HDR、四级联/七局部深度及API计数。
use super::*;
use crate::canvas_wgpu::scene::shadow_cascades::ShadowSliceKey;
#[path = "multi_draw_fixture.rs"]
mod fixture;

#[test]
#[ignore = "真实GPU：阴影固定MDI同原Mask/风动/地形LOD/八影响/双相机逐字输出及深度对照"]
fn shadow_multi_draw_matches_per_bin_images_depth_and_reduces_actual_api_calls() {
    let ctx = super::super::data_layers::fixture::context(false);
    assert!(ctx.supports_multi_draw_indexed_indirect());
    let (mut scene, assets, skin_assets) = fixture::input();
    for lod in [false, true] {
        let mut grouped = fixture::renderer(&ctx, &scene, &assets, true, lod);
        let mut legacy = fixture::renderer(&ctx, &scene, &assets, false, lod);
        // 先让原冷计划接纳资产、建立真实动态owner，再交付原姿态更新。
        f::draw(&mut grouped, &ctx);
        f::draw(&mut legacy, &ctx);
        for camera in 0..2 {
            scene.camera.as_mut().unwrap().position = [camera as f32 * 0.5, 0., 6.];
            grouped.set_scene(&scene);
            legacy.set_scene(&scene);
            // 两种提交消费同一正式动画更新，不只验证静态bind pose。
            for renderer in [&mut grouped, &mut legacy] {
                super::super::skinning::fixture::pose(
                    renderer,
                    &skin_assets,
                    camera + 1,
                    [0.25, 0.125],
                    camera != 0,
                );
            }
            let actual = f::draw(&mut grouped, &ctx);
            let reference = f::draw(&mut legacy, &ctx);
            if lod {
                for renderer in [&grouped, &legacy] {
                    let memory = renderer.diagnostics().mesh_lod_buffer_memory;
                    assert!(memory.terrain_capacity_bytes > 0);
                    assert!(memory.current_capacity_bytes <= memory.live_capacity_bytes);
                    assert_eq!(
                        memory.live_capacity_bytes,
                        memory.current_capacity_bytes + memory.retained_capacity_bytes
                    );
                }
            }
            let label = format!("shadow-mdi-lod-{lod}-camera-{camera}");
            for (suffix, capture) in [("merged", &actual), ("original", &reference)] {
                super::super::image::save(&format!("{label}-{suffix}"), "rgba", &capture.output);
                super::super::image::save(&format!("{label}-{suffix}"), "rgba16f", &capture.hdr);
            }
            assert_eq!(
                actual.output, reference.output,
                "同输入真实RGBA必须保持相同"
            );
            assert_eq!(actual.hdr, reference.hdr, "同输入真实HDR必须保持相同");
            compare_depth(&grouped, &legacy, &ctx, &label);
            for pass in [ProductionPass::ShadowMap, ProductionPass::LocalShadowMap] {
                let work = |renderer: &WgpuCanvasRenderer| {
                    renderer
                        .diagnostics()
                        .cpu_pass_timings
                        .iter()
                        .find(|t| t.pass == pass)
                        .unwrap()
                        .work
                };
                let merged = work(&grouped);
                let original = work(&legacy);
                assert!(
                    merged.multi_draw_indexed_indirect_calls > 0,
                    "{pass:?}必须实际MDI"
                );
                assert_eq!(merged.multi_draw_indexed_indirect_count_calls, 0);
                assert_eq!(original.multi_draw_indexed_indirect_calls, 0);
                assert!(merged.indirect_indexed_draw_calls < original.indirect_indexed_draw_calls);
                // 两条路径都按 PSO 和页切换绑定。合批不能改变状态边界，只减少绘制调用。
                // 在逐批路径也必须命中缓存，避免两端同时退化为每个 bin 重绑。
                assert!(original.pipeline_bind_calls > 0);
                assert!(original.geometry_page_bind_calls > 0);
                assert!(original.pipeline_bind_calls < original.indirect_indexed_draw_calls);
                assert!(original.geometry_page_bind_calls < original.indirect_indexed_draw_calls);
                assert_eq!(merged.pipeline_bind_calls, original.pipeline_bind_calls);
                assert_eq!(
                    merged.geometry_page_bind_calls,
                    original.geometry_page_bind_calls
                );
                // 原单条数量=合批条目+剩余singleton；不是GPU活动实例/三角形数量。
                let singletons =
                    merged.indirect_indexed_draw_calls - merged.multi_draw_indexed_indirect_calls;
                assert_eq!(
                    merged.multi_draw_argument_commands + u64::from(singletons),
                    u64::from(original.indirect_indexed_draw_calls)
                );
                eprintln!("{label} {pass:?}: 原={original:?} 合批={merged:?}");
            }
            super::super::image::save(
                &label,
                "json",
                &serde_json::to_vec_pretty(grouped.diagnostics()).unwrap(),
            );
        }
    }
}

fn compare_depth(
    actual: &WgpuCanvasRenderer,
    reference: &WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    label: &str,
) {
    for renderer in [actual, reference] {
        assert_eq!(renderer.scene.shadow_families.families().count(), 1);
        assert_eq!(
            renderer
                .scene
                .shadow_families
                .families()
                .next()
                .unwrap()
                .cascade_count,
            4
        );
        assert_eq!(renderer.scene.local_shadows.diagnostics().selected_faces, 7);
    }
    // 方向纹理未声明COPY_SRC；借原独立FS完整覆盖每层的保守min观测，不改生产usage。
    let mut written = false;
    for cascade in 0..4 {
        let key = ShadowSliceKey {
            family_slot: 0,
            cascade_index: cascade,
        };
        let read = |renderer, suffix| {
            super::super::cascaded_shadows::observation::depth(
                renderer,
                ctx,
                key,
                &format!("{label}-cascade-{cascade}-{suffix}"),
                false,
            )
        };
        let original = read(reference, "original");
        let merged = read(actual, "merged");
        assert_eq!(merged, original, "原四级联深度必须保持相同");
        written |= merged.iter().any(|bits| f32::from_bits(*bits) < 1.);
    }
    assert!(written, "级联有真实深度，不能靠清除色一致通过");
    let local = |renderer: &WgpuCanvasRenderer, suffix| {
        let owner = renderer.scene.local_shadows.lighting_snapshot().unwrap();
        observation::depth(
            owner.test_texture(),
            ctx,
            &format!("{label}-local-{suffix}"),
        )
    };
    let original = local(reference, "original");
    let merged = local(actual, "merged");
    assert_eq!(merged.len(), 7);
    assert_eq!(merged, original, "原Spot/Point七层全分辨率深度必须保持相同");
    assert!(merged.iter().flatten().any(|d| *d < 1.));
}
