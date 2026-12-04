//! 真Surface前景/孔域/内部对角、Game共帧与1/4×覆盖，不用空AOV假阳性。
use super::*;
use crate::production::SceneMsaaMode;

fn assert_outputs(before: &shared_surface::CapturedFrame, after: &shared_surface::CapturedFrame) {
    assert_eq!(before.0.len(), 96 * 48 * 4);
    assert_eq!(after.0.len(), before.0.len());
    assert_eq!(before.1.len(), 2);
    assert_eq!(after.1.len(), 2);
    assert_eq!(before.2.len(), 4);
    assert_eq!(after.2.len(), 4);
    for (a, b) in before.1.iter().zip(&after.1) {
        assert_eq!(a.0.view_id, b.0.view_id);
        assert_eq!(a.0.identity_generation, b.0.identity_generation);
        assert_eq!(a.0.scene_revision, b.0.scene_revision);
        assert_eq!(a.1.len(), 96 * 48);
        assert_eq!(a.2.len(), 96 * 48);
        assert_eq!(a.3.len(), 96 * 48);
        for view in [a, b] {
            assert!(view.1.iter().all(|v| v.is_finite()));
            assert!(view.2.iter().flatten().all(|v| v.is_finite()));
            assert!(
                view.3.iter().any(|&v| v != 0),
                "真实Surface producer不能两边空附件通过"
            );
        }
        assert_eq!(
            a.1.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
            b.1.iter().map(|v| v.to_bits()).collect::<Vec<_>>()
        );
        assert_eq!(
            a.2.iter().map(|v| v.map(f32::to_bits)).collect::<Vec<_>>(),
            b.2.iter().map(|v| v.map(f32::to_bits)).collect::<Vec<_>>()
        );
        assert_eq!(a.3, b.3);
    }
    for hits in [&before.2, &after.2] {
        for hit in hits {
            assert_eq!(hit.object_id.as_deref(), Some("contour-original"));
        }
    }
}

#[test]
#[ignore = "真实GPU：真实孔边可见、内部对角/桥不显、近前景遮挡、Game/Surface AOV与1/4×、Storage/Attributes"]
fn author_contour_shared_outputs_keep_real_hole_occlusion_and_game_material_contract() {
    assert!(std::env::var_os("XOR_RENDER_EVIDENCE_DIR").is_some());
    for attributes in [false, true] {
        let context = shared_surface::fixture::context(attributes);
        let validation = context
            .device()
            .push_error_scope(wgpu::ErrorFilter::Validation);
        for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
            let mut renderer = shared_surface::fixture::renderer(&context, samples, 0);
            let (scene, assets) = fixture::annulus_scene();
            renderer.set_assets(&assets);
            renderer.set_scene(&scene);
            let requests = shared_surface::fixture::requests(shared_surface::ALL);
            let prefix = format!(
                "contour-shared-attributes{attributes}-samples{}",
                samples.sample_count()
            );
            let capture = |renderer: &mut WgpuCanvasRenderer, label: &str| {
                shared_surface::submit(
                    shared_surface::encode(renderer, &context, shared_surface::EXTENT, &requests)
                        .unwrap(),
                    &context,
                    &format!("{prefix}-{label}"),
                )
            };
            renderer.set_display_style(CanvasDisplayStyle::Shaded);
            let before = capture(&mut renderer, "contour-shared-shaded");
            assert_eq!(renderer.scene.pipelines.contours.pipeline_count(), 0);
            renderer.set_display_style(CanvasDisplayStyle::ShadedEdges);
            let after = capture(&mut renderer, "contour-shared-edges");
            let count = renderer.scene.pipelines.contours.pipeline_count();
            assert!(count > 0, "显示真实作者轮廓时才准备PSO");
            assert_outputs(&before, &after);
            let pixel = |rgba: &[u8], x: usize, y: usize| {
                <[u8; 4]>::try_from(&rgba[(y * 96 + x) * 4..(y * 96 + x + 1) * 4]).unwrap()
            };
            for y in 0..48 {
                for x in 0..48 {
                    assert_eq!(
                        pixel(&before.0, x, y),
                        pixel(&after.0, x, y),
                        "普通Game主图逐字不变"
                    );
                }
            }
            for (x, y) in [(7, 23), (17, 23)] {
                assert_ne!(
                    pixel(&before.0, x + 48, y),
                    pixel(&after.0, x + 48, y),
                    "真实外边/孔边必须可见"
                );
            }
            for (x, y) in [(12, 35), (18, 35), (10, 23), (37, 23)] {
                assert_eq!(
                    pixel(&before.0, x + 48, y),
                    pixel(&after.0, x + 48, y),
                    "桥/内部对角/隐藏的后景作者边不得透出"
                );
            }
            for x in [23, 24] {
                for y in 8..40 {
                    assert_eq!(
                        pixel(&before.0, x + 48, y),
                        pixel(&after.0, x + 48, y),
                        "近前景实Surface必须遮挡真实轮廓"
                    );
                }
            }
            let cad = &after.1[1];
            let at = 23 * 96 + 48 + 20;
            assert!(
                cad.1[at] > 0.0 && cad.3[at] != 0,
                "孔域应显示后面的真实Surface而非伪造封孔"
            );
            assert_ne!(
                cad.3[at],
                cad.3[23 * 96 + 48 + 7],
                "孔域不得归入前面作者Face"
            );
            interaction_frames::apply(
                &mut renderer,
                vec![crate::canvas_scene::CanvasInstanceUpdate {
                    object_id: "contour-original".into(),
                    selected: Some(true),
                    ..Default::default()
                }],
            );
            renderer.set_display_style(CanvasDisplayStyle::Shaded);
            let selected_surface = capture(&mut renderer, "selected-surface");
            renderer.set_display_style(CanvasDisplayStyle::ShadedEdges);
            let selected_contour = capture(&mut renderer, "selected-contour");
            assert_eq!(
                renderer.scene.pipelines.contours.pipeline_count(),
                count,
                "稳态切风格应复用已有PSO"
            );
            assert_outputs(&selected_surface, &selected_contour);
            let orange = pixel(&selected_contour.0, 48 + 17, 23);
            assert!(
                orange[0] > orange[1] && orange[1] > orange[2],
                "选中孔边须沿原edge_color显示橙色，不能被蓝色面tint淹没：{orange:?}"
            );
            eprintln!(
                "author-contour attributes={attributes} samples={} actual programs={:?}",
                samples.sample_count(),
                renderer.diagnostics().scene_programs
            );
        }
        assert!(pollster::block_on(validation.pop()).is_none());
    }
}

#[test]
#[ignore = "真实GPU：Contour新PSO必须在原预算/身份事务中拒绝，不能draw时偷偷创建"]
fn author_contour_program_budget_rejects_before_publication_and_old_surface_recovers() {
    assert!(std::env::var_os("XOR_RENDER_EVIDENCE_DIR").is_some());
    let context = shared_surface::fixture::context(false);
    let mut config = interaction_frames::config("direct");
    let (scene, contours) = fixture::annulus_scene();
    let requests = shared_surface::fixture::requests(shared_surface::ALL);
    let shaded_renderer = |config| {
        let mut renderer =
            WgpuCanvasRenderer::try_with_context(&context, FORMAT, 1, config).unwrap();
        renderer.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Hidden);
        renderer.set_assets(&contours);
        renderer.set_scene(&scene);
        renderer.set_display_style(CanvasDisplayStyle::Shaded);
        renderer
    };
    // 同一资产和相机先测着色基线，再仅切换轮廓风格，隔离新增 PSO 的预算。
    let mut baseline = shaded_renderer(config);
    shared_surface::submit(
        shared_surface::encode(&mut baseline, &context, shared_surface::EXTENT, &requests).unwrap(),
        &context,
        "contour-budget-measure-plain",
    );
    config.scene_optional_pipeline_limit = baseline.diagnostics().scene_programs.prepared_pipelines;
    drop(baseline);
    let mut renderer = shaded_renderer(config);
    let before = shared_surface::submit(
        shared_surface::encode(&mut renderer, &context, shared_surface::EXTENT, &requests).unwrap(),
        &context,
        "contour-budget-old-surface",
    );
    assert_eq!(renderer.scene.pipelines.contours.prepared(), 0);
    renderer.set_display_style(CanvasDisplayStyle::ShadedEdges);
    assert!(matches!(
        shared_surface::encode(&mut renderer, &context, shared_surface::EXTENT, &requests),
        Err(crate::canvas_wgpu::CanvasRenderError::SceneProgramBudgetExceeded {
            prepared_pipelines, requested_pipelines, max_pipelines,
        }) if max_pipelines == config.scene_optional_pipeline_limit
            && prepared_pipelines + requested_pipelines > max_pipelines
    ));
    assert_eq!(
        renderer.scene.pipelines.contours.prepared(),
        0,
        "失败不能发布任何缺槽"
    );
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    let after = shared_surface::submit(
        shared_surface::encode(&mut renderer, &context, shared_surface::EXTENT, &requests).unwrap(),
        &context,
        "contour-budget-restored-surface",
    );
    assert_outputs(&before, &after);
    assert_eq!(before.0, after.0, "显式失败后旧资产仍完整可绘制");
}
