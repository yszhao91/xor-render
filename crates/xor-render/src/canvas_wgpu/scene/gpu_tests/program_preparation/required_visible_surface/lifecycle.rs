//! CAD→混合视图沿原 normal owner 发布一次，往返及晚到 view 都复用同一真实程序族。
use super::*;

#[test]
#[ignore = "真实GPU：CAD不建基础visible surface，首非CAD4/Legacy8，往返复用且required不吞optional"]
fn gpu_required_visible_surface_is_lazy_and_reuses_actual_family() {
    for legacy in [false, true] {
        let ctx = fixture::context(legacy);
        let (source, assets) = fixture::input();
        for (samples, optional) in [(SceneMsaaMode::Disabled, 0), (SceneMsaaMode::Msaa4x, 1)] {
            let label = format!("required-life-legacy{legacy}-{samples:?}");
            let config = fixture::config(samples, optional);
            let mut renderer = fixture::renderer(&ctx, &source, &assets, config, legacy);
            let visible = renderer.scene.pipelines.visible.as_ref().unwrap();
            let edges = (visible.edges.clone(), visible.highlight_edges.clone());
            let cad = fixture::draw(&mut renderer, &ctx, false);
            fixture::save(&format!("{label}-cad-only"), &ctx, &renderer, &cad);
            let constructed = observation::handles(&renderer);
            assert_eq!(
                constructed.len(),
                0,
                "只真实画CAD不得创建非CAD基础surface族"
            );
            assert_eq!(renderer.diagnostics().scene_programs.creation_attempts, 0);
            super::super::fixture::settle(&mut renderer, &ctx);

            let mut first = fixture::views(true);
            first.truncate(2);
            let cold = scene_msaa::fixture::encode(
                &mut renderer,
                &ctx,
                fixture::EXTENT,
                &first,
                1,
                true,
                true,
            )
            .unwrap()
            .submit(&ctx);
            let expected = if legacy { 8 } else { 4 };
            fixture::non_cad_surface(&cold);
            observation::published(&renderer, expected, expected as u64);
            assert!(
                renderer.diagnostics().work.indirect_indexed_draw_calls > 0,
                "必须实际执行非CAD可见列表绘制"
            );
            let handles = observation::handles(&renderer);
            let attempts = observation::count(&renderer, "required_visible_creation_attempts");
            let cpu = observation::count(&renderer, "required_visible_total_factory_cpu_ns");
            assert_eq!(attempts, 1);
            assert_eq!(renderer.diagnostics().scene_programs.creation_attempts, 0);
            fixture::save(&format!("{label}-first-non-cad"), &ctx, &renderer, &cold);
            for (step, mixed) in [false, true, false, true].into_iter().enumerate() {
                super::super::fixture::settle(&mut renderer, &ctx);
                let mut current = source.clone();
                if step >= 2 {
                    current.environment.mode = crate::canvas_scene::EnvironmentMode::Preview;
                }
                renderer.set_scene(&current);
                let actual = fixture::draw(&mut renderer, &ctx, mixed);
                assert_eq!(handles, observation::handles(&renderer));
                observation::published(&renderer, expected, 0);
                assert_eq!(
                    observation::count(&renderer, "required_visible_frame_factory_cpu_ns"),
                    0
                );
                assert_eq!(
                    observation::count(&renderer, "required_visible_creation_attempts"),
                    attempts
                );
                assert_eq!(
                    observation::count(&renderer, "required_visible_total_factory_cpu_ns"),
                    cpu
                );
                let mut direct_config = config;
                direct_config.gpu_visibility = false;
                let mut reference =
                    data_layers::fixture::renderer(&ctx, &current, &assets, direct_config);
                let reference = fixture::draw(&mut reference, &ctx, mixed);
                fixture::equal(
                    &format!("{label}-handoff-{step}-{mixed}"),
                    &actual,
                    &reference,
                );
            }
            let visible = renderer.scene.pipelines.visible.as_ref().unwrap();
            assert_eq!(
                edges,
                (visible.edges.clone(), visible.highlight_edges.clone())
            );
            f::json(
                &format!("{label}-family"),
                serde_json::json!({
                    "actual_distinct_handles":handles.len(), "cold_attempts":attempts,
                    "optional_limit":optional, "scene_programs":renderer.diagnostics().scene_programs,
                    "profiles":["Cad","Scene3D","Game"], "late_view":"Game于第二次mixed首次出现",
                    "proof":"同Device真实句柄身份、原帧RGBA/HDR；非驱动全局PSO计数"
                }),
            );
        }
    }
}
