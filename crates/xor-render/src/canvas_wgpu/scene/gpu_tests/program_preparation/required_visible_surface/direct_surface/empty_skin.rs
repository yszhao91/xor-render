//! 无view/空图不取缺槽；线框原保守冷目录和真实Skin Compute分别验证。
use super::*;
#[test]
#[ignore = "真实GPU：mask0空场景/无views与保守非零线框均无缺槽panic"]
fn gpu_required_direct_surface_empty_no_view_and_wireframe_keep_real_boundaries() {
    let ctx = visible_fixture::context(false);
    let (mut empty, assets) = fixture::source(0);
    empty.objects.clear();
    let mut actual = fixture::renderer(
        &ctx,
        &empty,
        &assets,
        SceneMsaaMode::Disabled,
        false,
        0,
        false,
    );
    let mut eager = fixture::renderer(
        &ctx,
        &empty,
        &assets,
        SceneMsaaMode::Disabled,
        false,
        0,
        false,
    );
    fixture::fill_eager(&mut eager, &ctx, false);
    let image = fixture::draw(&mut actual, &ctx, &[RenderCanvasProfile::Cad]);
    let expected = fixture::draw(&mut eager, &ctx, &[RenderCanvasProfile::Cad]);
    observation::published(&actual, 0, 0, false);
    assert!(actual.scene.mesh.indices.is_empty());
    fixture::equal("direct-empty", &image, &expected);
    let (source, assets) = fixture::source(0);
    let mut no_view = fixture::renderer(
        &ctx,
        &source,
        &assets,
        SceneMsaaMode::Disabled,
        false,
        0,
        false,
    );
    fixture::encode(&mut no_view, &ctx, &[], false)
        .unwrap()
        .submit(&ctx);
    observation::published(&no_view, 0, 0, false);
    let mut wire = fixture::renderer(
        &ctx,
        &source,
        &assets,
        SceneMsaaMode::Disabled,
        false,
        0,
        false,
    );
    let mut eager = fixture::renderer(
        &ctx,
        &source,
        &assets,
        SceneMsaaMode::Disabled,
        false,
        0,
        false,
    );
    wire.set_display_style(CanvasDisplayStyle::Wireframe);
    eager.set_display_style(CanvasDisplayStyle::Wireframe);
    fixture::fill_eager(&mut eager, &ctx, false);
    let image = fixture::draw(&mut wire, &ctx, &[RenderCanvasProfile::Cad]);
    let expected = fixture::draw(&mut eager, &ctx, &[RenderCanvasProfile::Cad]);
    observation::published(&wire, 1, 1, false);
    assert!(wire.diagnostics().work.submitted_lines > 0);
    fixture::equal("direct-wireframe-conservative", &image, &expected);
    fixture::save("direct-wireframe-conservative", &ctx, &wire, &image);
}

#[test]
#[ignore = "真实GPU：原八影响Skin/刚性动态actor真实Compute使Direct保守FULL4/8"]
fn gpu_required_direct_surface_dynamic_skin_uses_full_eager_equivalent() {
    for legacy in [false, true] {
        let ctx = visible_fixture::context(legacy);
        for rigid in [false, true] {
            let (source, assets) =
                crate::canvas_wgpu::scene::gpu_tests::skinning::fixture::scene(rigid);
            let mut actual = fixture::renderer(
                &ctx,
                &source,
                &assets,
                SceneMsaaMode::Disabled,
                false,
                1,
                legacy,
            );
            let mut eager = fixture::renderer(
                &ctx,
                &source,
                &assets,
                SceneMsaaMode::Disabled,
                false,
                1,
                legacy,
            );
            fixture::fill_eager(&mut eager, &ctx, legacy);
            let image = fixture::draw(&mut actual, &ctx, &[RenderCanvasProfile::Cad]);
            let expected = fixture::draw(&mut eager, &ctx, &[RenderCanvasProfile::Cad]);
            assert!(!actual.scene.mesh.skinning.actors.is_empty());
            observation::published(&actual, 15, 15, legacy);
            let label = format!("direct-skin-l{legacy}-rigid{rigid}");
            fixture::equal(&format!("{label}-bind"), &image, &expected);
            let handles = actual.scene.pipelines.surface.handles();
            fixture::settle(&mut actual, &ctx);
            fixture::settle(&mut eager, &ctx);
            // 原pose入口明确产生GPU更新；不能把初始bind可能无dispatch误称Compute覆盖。
            crate::canvas_wgpu::scene::gpu_tests::skinning::fixture::pose(
                &mut actual,
                &assets,
                1,
                [0.125, 0.],
                rigid,
            );
            crate::canvas_wgpu::scene::gpu_tests::skinning::fixture::pose(
                &mut eager,
                &assets,
                1,
                [0.125, 0.],
                rigid,
            );
            let image = fixture::draw(&mut actual, &ctx, &[RenderCanvasProfile::Cad]);
            let expected = fixture::draw(&mut eager, &ctx, &[RenderCanvasProfile::Cad]);
            let pass = actual
                .diagnostics()
                .cpu_pass_timings
                .iter()
                .find(|p| p.pass == crate::production::ProductionPass::Skinning)
                .unwrap();
            assert!(pass.work.compute_dispatches > 0);
            observation::published(&actual, 15, 0, legacy);
            assert_eq!(handles, actual.scene.pipelines.surface.handles());
            assert_eq!(actual.diagnostics().scene_programs.prepared_pipelines, 1);
            fixture::equal(&label, &image, &expected);
            fixture::save(&label, &ctx, &actual, &image);
        }
    }
}
