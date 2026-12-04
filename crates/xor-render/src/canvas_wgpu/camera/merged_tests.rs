//! 合并后保留上游缩放锚点与相机主光回归。
use super::*;
#[test]
fn perspective_and_orthographic_wheel_zoom_keep_cursor_anchor_stable() {
    let pointer = (0.76, 0.31);
    let aspect = 16.0 / 9.0;
    for orthographic in [false, true] {
        let mut camera = OrbitCamera::default();
        if orthographic {
            camera.standard_view(CanvasStandardView::Isometric);
        }
        let target_before = camera.target;
        let anchor_before = camera
            .zoom_anchor(pointer, aspect)
            .expect("光标射线应命中观察目标平面");
        let mut wheel = input(CanvasPointerPhase::Wheel, None, pointer.0, pointer.1);
        wheel.delta_y = 3.0;

        assert!(camera.handle_input(&wheel, aspect));

        let anchor_after = camera
            .zoom_anchor(pointer, aspect)
            .expect("缩放后光标射线仍应命中观察目标平面");
        assert!((anchor_after - anchor_before).length() <= 1.0e-4);
        assert!((camera.target - target_before).length() > 1.0e-4);
    }
}

#[test]
fn view_relative_light_direction_follows_front_and_back_views() {
    let mut camera = OrbitCamera::default();
    camera.standard_view(CanvasStandardView::Front);
    let front = camera.view_relative_direction(Vec3::new(0.0, 0.0, -1.0));
    camera.standard_view(CanvasStandardView::Back);
    let back = camera.view_relative_direction(Vec3::new(0.0, 0.0, -1.0));

    assert!(front.dot(Vec3::NEG_Z) > 0.999);
    assert!(back.dot(Vec3::Z) > 0.999);
}
fn input(
    phase: CanvasPointerPhase,
    button: Option<CanvasPointerButton>,
    normalized_x: f32,
    normalized_y: f32,
) -> CanvasPointerInput {
    CanvasPointerInput {
        phase,
        button,
        normalized_x,
        normalized_y,
        delta_x: 0.0,
        delta_y: 0.0,
        modifiers: Default::default(),
    }
}
