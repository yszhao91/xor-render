//! 100km偏移中的二进制精确小特征；多个view共享局部域且实际各路由参与。
use super::*;

#[test]
#[ignore = "真实GPU：f64源先减origin，多个world view及Direct/Storage/HISM/LOD/Count/Attributes与1/4×严格对照"]
fn world_sources_preserve_regional_small_features_and_all_surface_routes() {
    for attributes in [false, true] {
        let context = surface::fixture::context(attributes);
        if !attributes {
            microscope::observe(&context);
        }
        for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
            for route in 0..=if attributes { 0 } else { 3 } {
                let (mut local, assets) = surface::fixture::scene_assets();
                for object in &mut local.objects {
                    object.position[0] += 1.0 / 1024.0;
                    object.position[1] -= 1.0 / 2048.0;
                }
                let source = support::world(&local, ORIGIN);
                let frame = CanvasWorldFrame::new(ORIGIN, 1e-6).unwrap();
                assert_eq!(frame.localize(&source).unwrap(), local);
                assert_eq!(
                    source.objects[0].position[0] as f32 - ORIGIN[0] as f32,
                    0.0,
                    "先cast后相减确实丢失小特征，不能伪作本实现"
                );
                let requests = support::requests(&local);
                let world_views = support::world_requests(&requests, ORIGIN);
                let config = support::config(samples, route);
                let mut actual = support::renderer(&context, &assets, config);
                let mut reference = support::renderer(&context, &assets, config);
                actual.set_world_scene(&source, frame).unwrap();
                reference.set_scene(&local);
                let label = format!(
                    "e66-attributes{attributes}-samples{}-route{route}",
                    samples.sample_count()
                );
                let a = support::submit(
                    support::encode_world(&mut actual, &context, &world_views, surface::EXTENT)
                        .unwrap(),
                    &context,
                    &format!("{label}-actual"),
                );
                let b = support::submit(
                    support::encode_local(&mut reference, &context, &requests),
                    &context,
                    &format!("{label}-reference"),
                );
                evidence::facts(&format!("{label}-facts"), &actual, &a);
                evidence::equal(&a, &b, &label);
                assert!(a.frame.1.iter().all(|(m, _, _, _)| m.world_frame == frame));
                assert!(b
                    .frame
                    .1
                    .iter()
                    .all(|(m, _, _, _)| m.world_frame == CanvasWorldFrame::default()));
                assert_ne!(
                    a.frame.1[0].0.inverse_view_projection, a.frame.1[1].0.inverse_view_projection,
                    "两个真实view必须有不同pose"
                );
                let facts = actual.diagnostics();
                if route > 0 {
                    assert!(
                        facts.work.compute_dispatches > 0,
                        "实际Compute而非仅capability"
                    );
                }
                if route == 2 {
                    assert!(facts.visibility_buffer_memory.hierarchy_capacity_bytes > 0);
                }
                if route == 3 {
                    assert!(facts.mesh_lod_buffer_memory.selected_capacity_bytes > 0);
                }
                if route >= 2 && facts.capabilities.gpu_multi_draw_count {
                    let surface = facts
                        .cpu_pass_timings
                        .iter()
                        .find(|p| p.pass == ProductionPass::ScreenSurface)
                        .unwrap();
                    assert!(surface.work.multi_draw_indexed_indirect_count_calls > 0);
                }
            }
        }
    }
}
