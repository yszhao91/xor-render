//! 替换目录后旧未提交消费者必须保持自己版本；原始Device入口不能绕过准入。
use super::*;

#[test]
#[ignore = "真实GPU：多绘制普通/LOD目录替换，旧未提交命令及取消保持准确Color/HDR"]
fn pending_commands_keep_global_bases_after_replacement_and_cancellation() {
    let context = fixture::context();
    let assets = super::super::lod::fixture::assets();
    let scene = super::super::lod::fixture::scene();
    let requests = fixture::views();
    for lod in [false, true] {
        let policy = fixture::config(lod, true, SceneMsaaMode::Disabled);
        let reference_policy = fixture::config(lod, false, SceneMsaaMode::Disabled);
        let mut actual = fixture::renderer(&context, &scene, &assets, policy);
        let pending_a = fixture::encode(&mut actual, &context, &requests);
        assert!(actual.diagnostics().capabilities.gpu_multi_draw);
        let mut reference_a = fixture::renderer(&context, &scene, &assets, reference_policy);
        let expected_a = fixture::draw(&mut reference_a, &context, &requests);
        let mut next = scene.clone();
        let mut extra = scene.objects[0].clone();
        extra.id = "new-global-base".into();
        extra.mesh_asset = None;
        extra.shape = CanvasSceneShape::Sphere;
        extra.position = [0.0, -0.6, 4.0];
        extra.scale = [0.2; 3];
        next.objects.push(extra);
        actual.set_scene(&next);
        let actual_b = fixture::draw(&mut actual, &context, &requests);
        let mut reference_b = fixture::renderer(&context, &next, &assets, reference_policy);
        let expected_b = fixture::draw(&mut reference_b, &context, &requests);
        fixture::equal(
            &format!("mdi-lifetime-lod{lod}-new"),
            &actual_b,
            &expected_b,
        );
        // 先提交新版本，再提交原已编码A。不能让旧命令借用新目录、bases或引用表。
        let actual_a = pending_a.submit(&context);
        fixture::equal(
            &format!("mdi-lifetime-lod{lod}-old"),
            &actual_a,
            &expected_a,
        );
        drop(fixture::encode(&mut actual, &context, &requests));
        let after_cancel = fixture::draw(&mut actual, &context, &requests);
        fixture::equal(
            &format!("mdi-lifetime-lod{lod}-cancel"),
            &after_cancel,
            &expected_b,
        );
        fixture::diagnostics(&format!("mdi-lifetime-lod{lod}"), &actual);
    }
}

#[test]
#[ignore = "真实GPU：原始Device即使features齐全也不能冒充闭合实例flags；保持逐批提交"]
fn raw_device_entry_keeps_legacy_indexing_with_features_enabled() {
    let context = fixture::context();
    let scene = super::super::lod::fixture::scene();
    let assets = super::super::lod::fixture::assets();
    let mut raw = WgpuCanvasRenderer::with_config(
        context.device(),
        FORMAT,
        1,
        fixture::config(false, true, SceneMsaaMode::Disabled),
    );
    raw.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Hidden);
    raw.set_display_style(CanvasDisplayStyle::Shaded);
    raw.set_assets(&assets);
    raw.set_scene(&scene);
    let requests = fixture::views();
    let output = super::super::scene_msaa::fixture::encode(
        &mut raw,
        &context,
        fixture::EXTENT,
        &requests,
        1,
        false,
        true,
    )
    .unwrap()
    .submit(&context);
    let mut reference = fixture::renderer(
        &context,
        &scene,
        &assets,
        fixture::config(false, false, SceneMsaaMode::Disabled),
    );
    let expected = fixture::draw(&mut reference, &context, &requests);
    fixture::equal("mdi-raw-device-fallback", &output, &expected);
    assert!(!raw.diagnostics().capabilities.gpu_multi_draw);
    assert_eq!(raw.diagnostics().work.multi_draw_indexed_indirect_calls, 0);
    assert_eq!(
        raw.scene.indirect_index_mode,
        super::super::super::visibility::IndirectIndexMode::PerDrawBase
    );
    assert!(raw
        .diagnostics()
        .capabilities
        .degradations
        .iter()
        .any(|text| text.contains("GPU合批提交")));
    fixture::diagnostics("mdi-raw-device-fallback", &raw);
}
