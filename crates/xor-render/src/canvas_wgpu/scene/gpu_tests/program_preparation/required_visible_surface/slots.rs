//! 空场景零槽、逐个晚到光栅槽与同 Owner eager 参考真实出图。
use super::*;

#[test]
#[ignore = "真实GPU：Visible缺槽按实际来源增量发布，空场景不编译，Legacy/MSAA保图"]
fn gpu_required_visible_surface_partial_slots_match_eager_and_keep_handles() {
    for legacy in [false, true] {
        let ctx = fixture::context(legacy);
        let (source, assets) = fixture::input();
        for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
            let config = fixture::config(samples, 0);
            let mut empty = source.clone();
            empty.objects.clear();
            let mut actual = fixture::renderer(&ctx, &empty, &assets, config, legacy);
            let mut eager = fixture::renderer(&ctx, &empty, &assets, config, legacy);
            fixture::fill_visible_eager(&mut eager, &ctx, legacy);
            let initial = fixture::draw(&mut actual, &ctx, true);
            let expected = fixture::draw(&mut eager, &ctx, true);
            data_layers::fixture::equal("visible-empty-reference", &initial, &expected);
            observation::published(&actual, 0, 0);
            assert_eq!(
                observation::count(&actual, "required_visible_creation_attempts"),
                0
            );
            let factor = if legacy { 2 } else { 1 };
            let mut prior = Vec::new();
            for index in [0usize, 2, 1, 3] {
                empty.objects.push(source.objects[index].clone());
                actual.set_scene(&empty);
                eager.set_scene(&empty);
                let image = fixture::draw(&mut actual, &ctx, true);
                let expected = fixture::draw(&mut eager, &ctx, true);
                fixture::equal("visible-late-slot-reference", &image, &expected);
                let handles = observation::handles(&actual);
                assert!(
                    prior.iter().all(|h| handles.contains(h)),
                    "旧槽句柄不能替换"
                );
                observation::published(&actual, empty.objects.len() * factor, factor as u64);
                let label = format!("visible-slots-l{legacy}-{samples:?}-slot{index}");
                fixture::save(&label, &ctx, &actual, &image);
                fixture::save(&format!("{label}-eager"), &ctx, &eager, &expected);
                prior = handles;
                super::super::fixture::settle(&mut actual, &ctx);
                let warm = fixture::draw(&mut actual, &ctx, true);
                fixture::equal("visible-stable-reference", &warm, &image);
                observation::published(&actual, prior.len(), 0);
                assert_eq!(observation::handles(&actual), prior);
                if index == 0 {
                    for renderer in [&mut actual, &mut eager] {
                        renderer
                            .set_display_style(crate::canvas_scene::CanvasDisplayStyle::Wireframe);
                    }
                    let wire = fixture::draw(&mut actual, &ctx, true);
                    let expected = fixture::draw(&mut eager, &ctx, true);
                    fixture::equal("visible-wireframe-reference", &wire, &expected);
                    assert_eq!(observation::handles(&actual), prior);
                    assert!(actual.diagnostics().work.submitted_lines > 0);
                    for renderer in [&mut actual, &mut eager] {
                        renderer.set_display_style(crate::canvas_scene::CanvasDisplayStyle::Shaded);
                    }
                }
            }
            let mut no_view = fixture::renderer(&ctx, &source, &assets, config, legacy);
            scene_msaa::fixture::encode(&mut no_view, &ctx, fixture::EXTENT, &[], 1, true, false)
                .unwrap()
                .submit(&ctx);
            observation::published(&no_view, 0, 0);
            assert_eq!(
                observation::count(&no_view, "required_visible_creation_attempts"),
                0
            );
            f::json(
                &format!("visible-no-view-l{legacy}-{samples:?}"),
                serde_json::json!({
                    "actual_visible_handles":observation::handles(&no_view).len(),
                    "diagnostics":no_view.diagnostics(), "boundary":"真实提交且无可绘视图，不计为画质验收"
                }),
            );
        }
    }
}
