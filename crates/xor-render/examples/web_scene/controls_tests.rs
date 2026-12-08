//! 公开 Web 配置的独立合同；无 GPU，原生 example 测试可直接执行。
use super::{SceneConfig, request, scene};
use xor_render::canvas::RenderCanvasProfile;
use xor_render::canvas_scene::CanvasDisplayStyle;

fn valid() -> [f32; 10] {
    [30.0, 20.0, 8.0, 0.25, 0.7, 0.65, 0.0, 1500.0, 45.0, 50.0]
}

#[test]
fn web_configuration_rejects_nonfinite_shape_range_and_unknown_style() {
    assert!(SceneConfig::checked(&valid()[..9], "shaded").is_err());
    assert!(SceneConfig::checked(&[0.0; 11], "shaded").is_err());
    assert!(SceneConfig::checked(&valid(), "not-a-style").is_err());
    for index in 0..10 {
        for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut values = valid();
            values[index] = invalid;
            assert!(SceneConfig::checked(&values, "shaded").is_err());
        }
    }
    for (index, invalid) in [
        (0, 181.0),
        (1, 0.0),
        (2, 0.19),
        (2, 80.01),
        (3, -0.01),
        (4, 1.01),
        (5, 1.01),
        (6, -0.01),
        (7, 120_001.0),
        (8, -181.0),
        (9, 91.0),
    ] {
        let mut values = valid();
        values[index] = invalid;
        assert!(SceneConfig::checked(&values, "shaded").is_err());
    }
}

#[test]
fn close_detail_and_board_overview_remain_inside_camera_clip_domain() {
    for distance in [0.2, 2.9, 80.0] {
        let mut values = valid();
        values[2] = distance;
        assert!(SceneConfig::checked(&values, "shaded").is_ok());
    }
}

#[test]
fn web_configuration_updates_author_materials_sun_and_orbit_camera() {
    let values = [90.0, 30.0, 10.0, 0.1, 0.9, 0.2, 0.8, 20_000.0, 0.0, 30.0];
    let config = SceneConfig::checked(&values, "wireframe").unwrap();
    assert_eq!(config.style, CanvasDisplayStyle::Wireframe);
    let snapshot = config.scene();
    assert_eq!(snapshot.objects[0].material.inline_surface.roughness, 0.1);
    assert_eq!(snapshot.objects[0].material.inline_surface.metallic, 0.9);
    assert_eq!(snapshot.objects[1].material.inline_surface.roughness, 0.2);
    assert_eq!(snapshot.objects[1].material.inline_surface.metallic, 0.8);
    assert_eq!(snapshot.lights[0].intensity, 20_000.0);
    let direction = snapshot.lights[0].direction;
    assert!(direction[0].abs() < 1e-6);
    assert!((direction[1] + 0.5).abs() < 1e-6);
    assert!((direction[2] + 3.0_f32.sqrt() / 2.0).abs() < 1e-6);
    let camera = config.request(960, 540).view_camera.unwrap().camera;
    assert!((camera.position[0] - 5.0 * 3.0_f32.sqrt()).abs() < 1e-5);
    assert!((camera.position[1] - 5.5).abs() < 1e-6);
    assert!(camera.position[2].abs() < 1e-5);
    assert_eq!(camera.target, Some([0.0, 0.5, 0.0]));
}

#[test]
fn native_default_scene_is_unchanged_and_web_modes_use_original_enum() {
    let snapshot = scene();
    assert_eq!(snapshot.lights[0].direction, [-0.45, -0.75, -0.48]);
    assert_eq!(snapshot.lights[0].intensity, 1500.0);
    assert_eq!(request(960, 540).profile, RenderCanvasProfile::Game);
    assert_eq!(
        request(960, 540).view_camera.unwrap().camera.position,
        [4.0, 3.0, 6.0]
    );
    assert_eq!(
        SceneConfig::checked(&valid(), "shaded").unwrap().style,
        CanvasDisplayStyle::Shaded
    );
    assert_eq!(
        SceneConfig::checked(&valid(), "shaded-edges")
            .unwrap()
            .style,
        CanvasDisplayStyle::ShadedEdges
    );
}

#[test]
fn web_inspection_styles_use_scene_view_without_changing_game_policy() {
    for (style, profile) in [
        ("shaded", RenderCanvasProfile::Game),
        ("wireframe", RenderCanvasProfile::Scene3D),
        ("shaded-edges", RenderCanvasProfile::Scene3D),
    ] {
        let configured = SceneConfig::checked(&valid(), style).unwrap();
        assert_eq!(configured.request(960, 540).profile, profile);
    }
}
