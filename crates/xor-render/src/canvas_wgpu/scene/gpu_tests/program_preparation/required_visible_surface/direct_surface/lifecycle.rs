//! 小index晚到保原大index实际句柄，多view按原Scene/Game目录合并。
use super::*;
#[test]
#[ignore = "真实GPU：Direct晚到低槽保旧槽句柄、Game与CAD原Gizmo目录需求并集"]
fn gpu_required_direct_surface_late_slots_and_multiview_union_reuse_handles() {
    for legacy in [false, true] {
        let ctx = visible_fixture::context(legacy);
        let (mut source, assets) = fixture::source(3);
        let mut actual = fixture::renderer(
            &ctx,
            &source,
            &assets,
            SceneMsaaMode::Disabled,
            false,
            0,
            legacy,
        );
        let mut eager = fixture::renderer(
            &ctx,
            &source,
            &assets,
            SceneMsaaMode::Disabled,
            false,
            0,
            legacy,
        );
        fixture::fill_eager(&mut eager, &ctx, legacy);
        let first = fixture::draw(&mut actual, &ctx, &[RenderCanvasProfile::Cad]);
        let expected = fixture::draw(&mut eager, &ctx, &[RenderCanvasProfile::Cad]);
        fixture::equal(&format!("direct-late-l{legacy}-first"), &first, &expected);
        observation::published(&actual, 8, 8, legacy);
        let old = [
            observation::slot(&actual, 3, EnvironmentMode::Disabled),
            observation::slot(&actual, 3, EnvironmentMode::Preview),
        ];
        fixture::settle(&mut actual, &ctx);
        fixture::settle(&mut eager, &ctx);
        let (new_source, _) = fixture::source(0);
        let mut added = new_source.objects[0].clone();
        added.id = "late-low-slot".into();
        added.position[0] = 0.35;
        source.objects[0].position[0] = -0.35;
        source.objects.push(added);
        actual.set_scene(&source);
        eager.set_scene(&source);
        let late = fixture::draw(&mut actual, &ctx, &[RenderCanvasProfile::Cad]);
        let expected = fixture::draw(&mut eager, &ctx, &[RenderCanvasProfile::Cad]);
        observation::published(&actual, 9, 1, legacy);
        assert_eq!(
            old,
            [
                observation::slot(&actual, 3, EnvironmentMode::Disabled),
                observation::slot(&actual, 3, EnvironmentMode::Preview)
            ]
        );
        fixture::equal(&format!("direct-late-l{legacy}-added"), &late, &expected);
        fixture::save(
            &format!("direct-late-l{legacy}-added"),
            &ctx,
            &actual,
            &late,
        );
        let (mut scene, assets) = fixture::source(0);
        scene.objects[0].selected = true;
        let mut actual = fixture::renderer(
            &ctx,
            &scene,
            &assets,
            SceneMsaaMode::Disabled,
            false,
            0,
            legacy,
        );
        let mut eager = fixture::renderer(
            &ctx,
            &scene,
            &assets,
            SceneMsaaMode::Disabled,
            false,
            0,
            legacy,
        );
        actual.set_gizmo_mode(CanvasGizmoMode::Move);
        eager.set_gizmo_mode(CanvasGizmoMode::Move);
        fixture::fill_eager(&mut eager, &ctx, legacy);
        let game = fixture::draw(&mut actual, &ctx, &[RenderCanvasProfile::Game]);
        let expected = fixture::draw(&mut eager, &ctx, &[RenderCanvasProfile::Game]);
        observation::published(&actual, 1, 1, legacy);
        assert!(actual
            .scene
            .mesh
            .batches
            .iter()
            .any(|b| b.draw_domain
                == crate::canvas_wgpu::scene::mesh::SceneDrawDomain::EditorOverlay));
        fixture::equal(&format!("direct-union-l{legacy}-game"), &game, &expected);
        let old = observation::slot(&actual, 0, EnvironmentMode::Disabled);
        fixture::settle(&mut actual, &ctx);
        fixture::settle(&mut eager, &ctx);
        let profiles = [RenderCanvasProfile::Game, RenderCanvasProfile::Cad];
        let union = fixture::draw(&mut actual, &ctx, &profiles);
        let expected = fixture::draw(&mut eager, &ctx, &profiles);
        observation::published(&actual, 5, 4, legacy);
        assert_eq!(
            old,
            observation::slot(&actual, 0, EnvironmentMode::Disabled)
        );
        fixture::equal(&format!("direct-union-l{legacy}-both"), &union, &expected);
        fixture::save(
            &format!("direct-union-l{legacy}-both"),
            &ctx,
            &actual,
            &union,
        );
    }
}

#[test]
#[ignore = "真实GPU：Visible与单槽Direct同一次M1 required准入，optional0不吞额度"]
fn gpu_required_direct_and_visible_surface_share_one_m1_admission() {
    for legacy in [false, true] {
        let ctx = visible_fixture::context(legacy);
        let (source, assets) = fixture::source(2);
        let mut actual = fixture::renderer(
            &ctx,
            &source,
            &assets,
            SceneMsaaMode::Disabled,
            true,
            0,
            legacy,
        );
        let mut eager = fixture::renderer(
            &ctx,
            &source,
            &assets,
            SceneMsaaMode::Disabled,
            true,
            0,
            legacy,
        );
        fixture::fill_eager(&mut eager, &ctx, legacy);
        assert!(visible_observation::handles(&actual).is_empty());
        let profiles = [
            RenderCanvasProfile::Cad,
            RenderCanvasProfile::Scene3D,
            RenderCanvasProfile::Game,
        ];
        let image = fixture::draw(&mut actual, &ctx, &profiles);
        let expected = fixture::draw(&mut eager, &ctx, &profiles);
        observation::published(&actual, 4, 4, legacy);
        visible_observation::published(
            &actual,
            if legacy { 2 } else { 1 },
            if legacy { 2 } else { 1 },
        );
        assert_eq!(
            observation::count(&actual, "required_direct_creation_attempts"),
            1
        );
        assert_eq!(
            visible_observation::count(&actual, "required_visible_creation_attempts"),
            1
        );
        assert!(actual.diagnostics().work.indirect_indexed_draw_calls > 0);
        visible_fixture::non_cad_surface(&image);
        fixture::equal(
            &format!("direct-visible-l{legacy}-joint"),
            &image,
            &expected,
        );
        fixture::save(
            &format!("direct-visible-l{legacy}-joint"),
            &ctx,
            &actual,
            &image,
        );
        fixture::settle(&mut actual, &ctx);
        let warm = fixture::draw(&mut actual, &ctx, &profiles);
        observation::published(&actual, 4, 0, legacy);
        visible_observation::published(&actual, if legacy { 2 } else { 1 }, 0);
        fixture::equal(&format!("direct-visible-l{legacy}-warm"), &warm, &image);
    }
}
