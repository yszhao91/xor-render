//! 直接验证解析HDR的四分之一覆盖，而不是以颜色变化或宿主4×冒充场景MSAA。
use super::{fixture::*, *};

#[test]
#[ignore = "真实GPU：闭合Context生产4×几何覆盖/单采样HDR解析，宿主1×及4×输出一致"]
fn production_msaa4x_resolves_geometric_coverage_with_host_one_and_four_samples() {
    let context = context();
    let request = request(
        "MSAA几何覆盖",
        PhysicalCanvasRect::new(0, 0, 64, 64),
        RenderCanvasProfile::Cad,
    );
    let config = config(SceneMsaaMode::Msaa4x, u64::MAX);
    let mut on = renderer(&context, config, 1);
    let actual = capture(&mut on, &context, std::slice::from_ref(&request));
    let (scene, assets) = triangle();
    let mut off = WgpuCanvasRenderer::with_config(
        context.device(),
        FORMAT,
        1,
        ProductionRendererConfig {
            scene_msaa: SceneMsaaMode::Disabled,
            ..config
        },
    );
    off.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Hidden);
    off.set_display_style(CanvasDisplayStyle::Shaded);
    off.set_scene(&scene);
    off.set_assets(&assets);
    let baseline = encode(
        &mut off,
        &context,
        [64, 64],
        std::slice::from_ref(&request),
        1,
        false,
        true,
    )
    .unwrap()
    .submit(&context);
    let mut partial = 0;
    for index in 0..64 * 64 {
        let color = super::super::hdr_probe::pixel(&actual.hdr, index);
        let old = super::super::hdr_probe::pixel(&baseline.hdr, index);
        assert!(
            old[0] == 0.0 || old[0] == 1.0 / 64.0,
            "Disabled必须没有分数覆盖"
        );
        let coverage = color[0] * 64.0;
        assert!((0.0..=1.0).contains(&coverage));
        assert!(
            (coverage * 4.0 - (coverage * 4.0).round()).abs() < 0.00001,
            "解析必须来自实际四样本覆盖 {coverage}"
        );
        assert_eq!(color[0], color[1]);
        assert_eq!(color[1], color[2]);
        if coverage > 0.0 && coverage < 1.0 {
            partial += 1;
        }
    }
    assert!(partial > 16, "真实斜边须包含多个分数覆盖像素");
    for y in 32..43 {
        for x in 26..38 {
            let index = (y * 64 + x) * 4;
            assert_eq!(
                &actual.output[index..index + 4],
                &baseline.output[index..index + 4],
                "平坦内部不应模糊或重复编码"
            );
        }
    }
    assert!(actual.output.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    let targets = on.scene.targets.as_ref().unwrap();
    assert_eq!(targets.hdr_attachment().texture().sample_count(), 4);
    assert_eq!(targets.depth.texture().sample_count(), 4);
    assert_eq!(targets.hdr.texture().sample_count(), 1);
    assert!(targets.hdr_resolve_target().is_some());
    let shadow = on.scene.shadow_families.family_for_view(0);
    for view in [&targets.bloom_a, &targets.bloom_b, shadow.view] {
        assert_eq!(view.texture().sample_count(), 1);
    }
    assert_eq!(targets.logical_bytes(), 56 * 64 * 64 + 8);
    assert_eq!(targets.resource_count(), 4);
    assert_eq!(targets.msaa_color_capacity_bytes(), 32 * 64 * 64);
    assert_eq!(targets.msaa_depth_capacity_bytes(), 16 * 64 * 64);
    let old_targets = off.scene.targets.as_ref().unwrap();
    assert_eq!(old_targets.hdr_attachment().texture().sample_count(), 1);
    assert!(old_targets.hdr_resolve_target().is_none());
    assert_eq!(old_targets.logical_bytes(), 12 * 64 * 64 + 8);
    assert_eq!(
        on.diagnostics().passes,
        off.diagnostics().passes,
        "自动resolve不产生虚假新Pass"
    );

    let mut host4 = renderer(&context, config, 4);
    let resolved = encode(
        &mut host4,
        &context,
        [64, 64],
        std::slice::from_ref(&request),
        4,
        true,
        true,
    )
    .unwrap()
    .submit(&context);
    assert_eq!(resolved.hdr, actual.hdr, "外部采样不改变内部HDR覆盖");
    assert!(
        actual
            .output
            .iter()
            .zip(&resolved.output)
            .all(|(a, b)| a.abs_diff(*b) <= 1),
        "同一4×场景解析到宿主1×/4×仅允许量化差异"
    );
    super::super::image::save("msaa4x-disabled-reference", "rgba", &baseline.output);
    save("msaa4x-host1-coverage", &on, &context, &actual);
    save("msaa4x-host4-coverage", &host4, &context, &resolved);
}
