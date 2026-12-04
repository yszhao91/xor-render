//! 四手性实际PSO+MSAA+Legacy两ambient路径，图像参考确实先eager。
use super::*;
#[test]
#[ignore = "真实GPU：Direct四槽/Legacy8/MSAA与M1前真实eager同Owner参考RGBA/HDR"]
fn gpu_required_direct_surface_four_slots_legacy_msaa_match_eager() {
    for legacy in [false, true] {
        let ctx = visible_fixture::context(legacy);
        for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
            for index in 0..4 {
                let (mut source, assets) = fixture::source(index);
                let mut actual =
                    fixture::renderer(&ctx, &source, &assets, samples, false, 0, legacy);
                let mut eager =
                    fixture::renderer(&ctx, &source, &assets, samples, false, 0, legacy);
                fixture::fill_eager(&mut eager, &ctx, legacy);
                let mut blank_source = source.clone();
                blank_source.objects.clear();
                let mut blank =
                    fixture::renderer(&ctx, &blank_source, &assets, samples, false, 0, legacy);
                for (step, mode) in [EnvironmentMode::Disabled, EnvironmentMode::Preview]
                    .into_iter()
                    .enumerate()
                {
                    source.environment.mode = mode;
                    actual.set_scene(&source);
                    eager.set_scene(&source);
                    blank_source.environment.mode = mode;
                    blank.set_scene(&blank_source);
                    let image = fixture::draw(&mut actual, &ctx, &[RenderCanvasProfile::Cad]);
                    let expected = fixture::draw(&mut eager, &ctx, &[RenderCanvasProfile::Cad]);
                    let background = fixture::draw(&mut blank, &ctx, &[RenderCanvasProfile::Cad]);
                    let label = format!("direct-slots-l{legacy}-{samples:?}-i{index}-s{step}");
                    assert_ne!(
                        image.output, background.output,
                        "真实作者表面不得与空场景相同"
                    );
                    assert!(actual.diagnostics().work.indexed_draw_calls > 0);
                    observation::published(
                        &actual,
                        1 << index,
                        if step == 0 { 1 << index } else { 0 },
                        legacy,
                    );
                    assert_eq!(
                        observation::count(&actual, "required_direct_creation_attempts"),
                        1
                    );
                    assert_eq!(actual.diagnostics().scene_programs.prepared_pipelines, 0);
                    fixture::equal(&label, &image, &expected);
                    fixture::save(&label, &ctx, &actual, &image);
                    fixture::settle(&mut actual, &ctx);
                    fixture::settle(&mut eager, &ctx);
                    fixture::settle(&mut blank, &ctx);
                }
            }
        }
    }
}
