//! 原完整默认配置保留128与GPU可见性，不用显式4096或缩减特性冒充默认成功。
use super::*;
fn renderer(
    context: &Arc<xor_gpu::GpuContext>,
    f: &fixture::Fixture,
    scene: &CanvasSceneSnapshot,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig::default();
    assert_eq!(config.scene_optional_pipeline_limit, 128);
    assert!(config.gpu_visibility);
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_simulation_time_seconds(0.25).unwrap();
    renderer.set_assets(&f.assets);
    renderer.set_scene(scene);
    renderer
}
#[test]
#[ignore = "实际GPU：完整默认128/visibility true同场16程序，Storage/Attrs和Main/AOV"]
fn typed_python_gpu_capacity_default_visibility_and_budget_accept_sixteen_programs() {
    for attributes in [false, true] {
        let context = base::context(attributes);
        let f = fixture::input(16, false);
        let label = format!("typed-python-capacity-default-attributes{attributes}");
        let mut actual = renderer(&context, &f, &f.actual);
        let image = capture::submit(
            life_support::pending(&mut actual, &context, &f.actual, true),
            &context,
            &format!("{label}-actual"),
        );
        let mut reference = renderer(&context, &f, &f.reference);
        let expected = capture::submit(
            life_support::pending(&mut reference, &context, &f.reference, true),
            &context,
            &format!("{label}-builtin"),
        );
        capture::equal_surface(&image, &expected);
        support::visible(&image, 16);
        let first = actual.diagnostics().clone();
        assert_eq!(first.scene_programs.pipeline_limit, 128);
        assert_eq!(actual.scene.pipelines.storage_instances, !attributes);
        assert_eq!(actual.scene.pipelines.visible.is_some(), !attributes);
        if !attributes {
            assert!(
                first.work.indirect_indexed_draw_calls > 0,
                "默认可见性必须实际走间接绘制，而不是只有开关"
            );
        }
        let stable = capture::submit(
            life_support::pending(&mut actual, &context, &f.actual, true),
            &context,
            &format!("{label}-stable"),
        );
        capture::equal_surface(&stable, &expected);
        assert_eq!(
            actual.diagnostics().scene_programs.frame_created_pipelines,
            0
        );
        fact(
            &format!("{label}-facts"),
            serde_json::json!({"attributes":attributes,"programs":16,"default_config":true,
            "pipeline_limit":128,"gpu_visibility":true,"first":first,"stable":actual.diagnostics()}),
        );
    }
}
