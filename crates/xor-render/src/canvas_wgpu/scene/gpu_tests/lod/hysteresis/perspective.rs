//! 实际透视VP的进入/保持/细化；深度扰动项按独立解析界记录。
use super::*;

fn scene(distance: f32) -> CanvasSceneSnapshot {
    let mut scene = support::scene(4.0);
    let camera = scene.camera.as_mut().unwrap();
    camera.position = [0.0, 0.0, distance];
    camera.projection = CanvasProjection::Perspective {
        vertical_fov_degrees: 60.0,
        near: 0.1,
        far: 100.0,
    };
    scene
}

#[test]
#[ignore = "真实GPU：透视深度扰动保守界的粗层进入/滞回保留/立即base，非CPU模拟"]
fn public_lod_gpu_hysteresis_perspective_keeps_original_error_upper_bound() {
    let (device, queue) = device(false);
    let requests = [support::view("perspective", 0)];
    let mut renderer =
        fixture::renderer(&device, &scene(4.0), &fixture::assets(), support::config());
    for (index, distance, level) in [(0, 4.0, 0), (1, 8.0, 1), (2, 4.0, 1), (3, 3.0, 0)] {
        let d = f64::from(distance);
        let bound = 32.5 * 0.125 * 3.0_f64.sqrt() * (d + 1.0) / (d * d);
        let json = serde_json::json!({"distance":distance,"independent_screen_bound":bound,
            "enter_threshold":2.0,"keep_threshold":2.5,"expected":level});
        super::super::super::image::save(
            &format!("lod-history-perspective-{index}-oracle"),
            "json",
            serde_json::to_string_pretty(&json).unwrap().as_bytes(),
        );
        support::verify(
            &mut renderer,
            &device,
            &queue,
            &scene(distance),
            &requests,
            &[level],
            &format!("lod-history-perspective-{index}"),
        );
    }
    let mut near = scene(8.0);
    near.camera.as_mut().unwrap().projection = CanvasProjection::Perspective {
        vertical_fov_degrees: 60.0,
        near: 8.0,
        far: 100.0,
    };
    renderer.set_scene(&near);
    let actual = capture::draw(&mut renderer, &device, &queue, &requests);
    capture::save("lod-history-near-actual", &actual);
    let state = support::state(&renderer, &device, &queue, "lod-history-near-state");
    let mut cfg = support::config();
    cfg.gpu_mesh_lod = false;
    let mut reference = fixture::renderer(&device, &near, &fixture::assets(), cfg);
    let expected = capture::draw(&mut reference, &device, &queue, &requests);
    capture::full_equal("lod-history-near-reference", &actual, &expected);
    assert_eq!(support::selected(&state, 0), 0);
    assert!(support::history_row(&state, 0)
        .iter()
        .all(|word| *word == 0));
}
