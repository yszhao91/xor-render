//! 原动态 Skin 的手性保守资格必须同时保护 Visible，不从静态绑定姿态猜槽。
use super::*;

#[test]
#[ignore = "真实GPU：Visible动态Skin保守FULL，实际Compute和负缩放变化与eager一致"]
fn gpu_required_visible_surface_dynamic_skin_and_mirroring_keep_full_slots() {
    for legacy in [false, true] {
        let ctx = fixture::context(legacy);
        let count = if legacy { 8 } else { 4 };
        for rigid in [false, true] {
            let (mut source, assets) =
                crate::canvas_wgpu::scene::gpu_tests::skinning::fixture::scene(rigid);
            let config = fixture::config(SceneMsaaMode::Disabled, 1);
            let mut actual = fixture::renderer(&ctx, &source, &assets, config, legacy);
            let mut eager = fixture::renderer(&ctx, &source, &assets, config, legacy);
            fixture::fill_visible_eager(&mut eager, &ctx, legacy);
            let image = fixture::draw(&mut actual, &ctx, true);
            let expected = fixture::draw(&mut eager, &ctx, true);
            assert!(!actual.scene.mesh.skinning.actors.is_empty());
            assert_eq!(observation::handles(&actual).len(), count);
            assert_eq!(
                observation::count(&actual, "required_visible_frame_created_pipelines"),
                count as u64
            );
            fixture::equal("visible-skin-bind", &image, &expected);
            let handles = observation::handles(&actual);
            super::super::fixture::settle(&mut actual, &ctx);
            super::super::fixture::settle(&mut eager, &ctx);
            for renderer in [&mut actual, &mut eager] {
                crate::canvas_wgpu::scene::gpu_tests::skinning::fixture::pose(
                    renderer,
                    &assets,
                    1,
                    [0.125, 0.],
                    rigid,
                );
            }
            let image = fixture::draw(&mut actual, &ctx, true);
            let expected = fixture::draw(&mut eager, &ctx, true);
            let pass = actual
                .diagnostics()
                .cpu_pass_timings
                .iter()
                .find(|p| p.pass == crate::production::ProductionPass::Skinning)
                .unwrap();
            assert!(pass.work.compute_dispatches > 0);
            assert_eq!(handles, observation::handles(&actual));
            assert_eq!(
                observation::count(&actual, "required_visible_frame_created_pipelines"),
                0
            );
            fixture::equal("visible-skin-pose", &image, &expected);
            fixture::save(
                &format!("visible-skin-l{legacy}-rigid{rigid}-pose"),
                &ctx,
                &actual,
                &image,
            );
            source.objects[0].scale[0] *= -1.;
            actual.set_scene(&source);
            eager.set_scene(&source);
            let image = fixture::draw(&mut actual, &ctx, true);
            let expected = fixture::draw(&mut eager, &ctx, true);
            assert_eq!(handles, observation::handles(&actual));
            assert_eq!(
                observation::count(&actual, "required_visible_frame_created_pipelines"),
                0
            );
            fixture::equal("visible-skin-mirror", &image, &expected);
            fixture::save(
                &format!("visible-skin-l{legacy}-rigid{rigid}"),
                &ctx,
                &actual,
                &image,
            );
        }
    }
}
